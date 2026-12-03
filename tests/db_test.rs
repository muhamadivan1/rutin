//! Integration test lapisan database (src/db/).

mod common;

use chrono::{NaiveDate, Weekday};
use rutin::db::checkins;
use rutin::db::habits::{self, HabitInput};
use rutin::db::users::{self, CreateUserError};
use rutin::domain::habit::HabitColor;
use rutin::domain::schedule::Schedule;
use rutin::domain::streak;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn olahraga() -> HabitInput {
    HabitInput {
        name: "Olahraga".to_string(),
        description: Some("30 menit jalan kaki".to_string()),
        icon: "🏃".to_string(),
        color: HabitColor::Blue,
        schedule: Schedule::from_weekdays(&[Weekday::Mon, Weekday::Wed, Weekday::Fri]).unwrap(),
    }
}

// ---------- users ----------

#[tokio::test]
async fn create_and_find_user() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;

    let by_email = users::find_by_email(&pool, "ivan@example.com")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(by_email.id, user.id);

    let by_id = users::find_by_id(&pool, user.id).await.unwrap().unwrap();
    assert_eq!(by_id.email, "ivan@example.com");
}

#[tokio::test]
async fn email_lookup_is_case_insensitive() {
    let pool = common::test_pool().await;
    common::create_user(&pool, "ivan@example.com").await;

    let found = users::find_by_email(&pool, "IVAN@Example.com")
        .await
        .unwrap();
    assert!(found.is_some());
}

#[tokio::test]
async fn duplicate_email_is_rejected() {
    let pool = common::test_pool().await;
    common::create_user(&pool, "ivan@example.com").await;

    let err = users::create(&pool, "Ivan@Example.com", "Lain", "hash")
        .await
        .unwrap_err();
    assert!(matches!(err, CreateUserError::EmailTaken));
}

#[tokio::test]
async fn unknown_user_returns_none() {
    let pool = common::test_pool().await;
    assert!(users::find_by_id(&pool, 999).await.unwrap().is_none());
}

#[tokio::test]
async fn debug_output_hides_password_hash() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let printed = format!("{user:?}");
    assert!(!printed.contains("hash-palsu"));
    assert!(printed.contains("[disembunyikan]"));
}

// ---------- habits ----------

#[tokio::test]
async fn create_and_list_habits() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;

    let habit = habits::create(&pool, user.id, &olahraga()).await.unwrap();
    assert_eq!(habit.name, "Olahraga");
    assert_eq!(habit.color, HabitColor::Blue);
    assert_eq!(habit.schedule.bits(), 21);
    assert_eq!(habit.description.as_deref(), Some("30 menit jalan kaki"));

    let list = habits::list_for_user(&pool, user.id).await.unwrap();
    assert_eq!(list, vec![habit]);
}

#[tokio::test]
async fn habit_without_description_is_stored_as_none() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let input = HabitInput {
        description: None,
        ..olahraga()
    };

    let habit = habits::create(&pool, user.id, &input).await.unwrap();
    assert_eq!(habit.description, None);
}

#[tokio::test]
async fn empty_habit_name_is_rejected_by_database() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let input = HabitInput {
        name: String::new(),
        ..olahraga()
    };

    assert!(habits::create(&pool, user.id, &input).await.is_err());
}

#[tokio::test]
async fn update_habit() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let habit = habits::create(&pool, user.id, &olahraga()).await.unwrap();

    let changed = HabitInput {
        name: "Lari pagi".to_string(),
        schedule: Schedule::DAILY,
        ..olahraga()
    };
    let updated = habits::update(&pool, user.id, habit.id, &changed)
        .await
        .unwrap()
        .unwrap();

    assert_eq!(updated.name, "Lari pagi");
    assert!(updated.schedule.is_daily());
    assert_eq!(updated.created_at, habit.created_at);
}

#[tokio::test]
async fn delete_habit() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let habit = habits::create(&pool, user.id, &olahraga()).await.unwrap();

    assert!(habits::delete(&pool, user.id, habit.id).await.unwrap());
    assert!(!habits::delete(&pool, user.id, habit.id).await.unwrap());
    assert!(
        habits::list_for_user(&pool, user.id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn users_cannot_touch_other_users_habits() {
    let pool = common::test_pool().await;
    let ivan = common::create_user(&pool, "ivan@example.com").await;
    let budi = common::create_user(&pool, "budi@example.com").await;
    let habit = habits::create(&pool, ivan.id, &olahraga()).await.unwrap();

    // Budi mencoba membaca, mengubah, dan menghapus habit milik Ivan.
    assert!(
        habits::find_for_user(&pool, budi.id, habit.id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        habits::update(&pool, budi.id, habit.id, &olahraga())
            .await
            .unwrap()
            .is_none()
    );
    assert!(!habits::delete(&pool, budi.id, habit.id).await.unwrap());
    assert!(
        habits::list_for_user(&pool, budi.id)
            .await
            .unwrap()
            .is_empty()
    );

    // Habit Ivan tetap utuh.
    assert!(
        habits::find_for_user(&pool, ivan.id, habit.id)
            .await
            .unwrap()
            .is_some()
    );
}

// ---------- checkins ----------

#[tokio::test]
async fn checkin_is_unique_per_day() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let habit = habits::create(&pool, user.id, &olahraga()).await.unwrap();

    assert!(
        checkins::insert(&pool, habit.id, d(2026, 12, 2))
            .await
            .unwrap()
    );
    assert!(
        !checkins::insert(&pool, habit.id, d(2026, 12, 2))
            .await
            .unwrap()
    );
    assert_eq!(checkins::count_for_user(&pool, user.id).await.unwrap(), 1);
}

#[tokio::test]
async fn cancel_checkin() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let habit = habits::create(&pool, user.id, &olahraga()).await.unwrap();
    checkins::insert(&pool, habit.id, d(2026, 12, 2))
        .await
        .unwrap();

    assert!(
        checkins::delete(&pool, habit.id, d(2026, 12, 2))
            .await
            .unwrap()
    );
    assert!(
        !checkins::delete(&pool, habit.id, d(2026, 12, 2))
            .await
            .unwrap()
    );
    assert!(
        checkins::dates_for_habit(&pool, habit.id)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn dates_are_returned_sorted() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let habit = habits::create(&pool, user.id, &olahraga()).await.unwrap();

    for date in [d(2026, 12, 2), d(2025, 12, 31), d(2026, 1, 1)] {
        checkins::insert(&pool, habit.id, date).await.unwrap();
    }

    let dates: Vec<NaiveDate> = checkins::dates_for_habit(&pool, habit.id)
        .await
        .unwrap()
        .into_iter()
        .collect();
    assert_eq!(dates, vec![d(2025, 12, 31), d(2026, 1, 1), d(2026, 12, 2)]);
}

#[tokio::test]
async fn deleting_habit_deletes_its_checkins() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let habit = habits::create(&pool, user.id, &olahraga()).await.unwrap();
    checkins::insert(&pool, habit.id, d(2026, 12, 2))
        .await
        .unwrap();

    habits::delete(&pool, user.id, habit.id).await.unwrap();

    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM checkins")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(remaining, 0);
}

#[tokio::test]
async fn count_only_includes_own_habits() {
    let pool = common::test_pool().await;
    let ivan = common::create_user(&pool, "ivan@example.com").await;
    let budi = common::create_user(&pool, "budi@example.com").await;
    let ivan_habit = habits::create(&pool, ivan.id, &olahraga()).await.unwrap();
    let budi_habit = habits::create(&pool, budi.id, &olahraga()).await.unwrap();

    checkins::insert(&pool, ivan_habit.id, d(2026, 11, 30))
        .await
        .unwrap();
    checkins::insert(&pool, ivan_habit.id, d(2026, 12, 2))
        .await
        .unwrap();
    checkins::insert(&pool, budi_habit.id, d(2026, 12, 2))
        .await
        .unwrap();

    assert_eq!(checkins::count_for_user(&pool, ivan.id).await.unwrap(), 2);
    assert_eq!(checkins::count_for_user(&pool, budi.id).await.unwrap(), 1);
}

// ---------- database + domain ----------

#[tokio::test]
async fn streak_from_stored_checkins() {
    let pool = common::test_pool().await;
    let user = common::create_user(&pool, "ivan@example.com").await;
    let habit = habits::create(&pool, user.id, &olahraga()).await.unwrap();

    // Sen 30 Nov dan Rab 2 Des selesai; hari ini Kamis 3 Des (libur).
    checkins::insert(&pool, habit.id, d(2026, 11, 30))
        .await
        .unwrap();
    checkins::insert(&pool, habit.id, d(2026, 12, 2))
        .await
        .unwrap();

    let dates = checkins::dates_for_habit(&pool, habit.id).await.unwrap();
    let result = streak::compute(habit.schedule, &dates, d(2026, 12, 3));
    assert_eq!(result.current, 2);
    assert_eq!(result.longest, 2);
}
