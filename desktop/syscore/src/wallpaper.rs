//! Which wallpaper to show right now. Pure: the caller supplies the clock.
use chrono::{Duration, NaiveTime, Timelike};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallpaperMode {
    Bundled,
    Photo,
    Slideshow,
    TimeOfDay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Bundled(String),
    Photo(String),
}

fn secs(t: NaiveTime) -> i64 {
    i64::from(t.num_seconds_from_midnight())
}

/// dawn = sunrise +-1 h, sunrise = the day until 1 h before sunset,
/// monsoon = sunset +-1 h, night = the rest. Without sun data: 06:00/18:00.
pub fn time_of_day(now: NaiveTime, sun: Option<(NaiveTime, NaiveTime)>) -> &'static str {
    let (rise, set) = sun.unwrap_or((
        NaiveTime::from_hms_opt(6, 0, 0).unwrap(),
        NaiveTime::from_hms_opt(18, 0, 0).unwrap(),
    ));
    let h = Duration::hours(1).num_seconds();
    let (n, rise, set) = (secs(now), secs(rise), secs(set));
    if (rise - h..rise + h).contains(&n) {
        "dawn"
    } else if (rise + h..set - h).contains(&n) {
        "sunrise"
    } else if (set - h..set + h).contains(&n) {
        "monsoon"
    } else {
        "night"
    }
}

/// `(now_unix / 60 / minutes) % count`, so a restart doesn't reset the rotation.
pub fn slideshow_index(count: usize, minutes: u32, now_unix: u64) -> Option<usize> {
    if count == 0 || minutes == 0 {
        return None;
    }
    Some(((now_unix / 60 / u64::from(minutes)) % count as u64) as usize)
}

#[allow(clippy::too_many_arguments)]
pub fn resolve(
    mode: WallpaperMode,
    bundled: &str,
    photo: &str,
    slideshow: &[String],
    minutes: u32,
    now_unix: u64,
    sun: Option<(NaiveTime, NaiveTime)>,
    now: NaiveTime,
) -> Source {
    match mode {
        WallpaperMode::Bundled => Source::Bundled(bundled.to_string()),
        WallpaperMode::Photo => Source::Photo(photo.to_string()),
        WallpaperMode::Slideshow => match slideshow_index(slideshow.len(), minutes, now_unix) {
            Some(i) => Source::Photo(slideshow[i].clone()),
            None => Source::Bundled(bundled.to_string()),
        },
        WallpaperMode::TimeOfDay => Source::Bundled(time_of_day(now, sun).to_string()),
    }
}
