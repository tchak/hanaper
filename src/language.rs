//! What something is written in: its words come from `lang/`, and its numbers, dates and lists from
//! the Unicode CLDR, which `Intl` goes by too. So the server and the browser write them alike.

use icu_calendar::Iso;
use icu_datetime::fieldsets::{T, YMD, YMDT};
use icu_datetime::input::{Date, DateTime, Time};
use icu_datetime::options::TimePrecision;
use icu_datetime::{DateTimeFormatter, NoCalendarFormatter};
use icu_decimal::DecimalFormatter;
use icu_decimal::input::Decimal;
use icu_list::ListFormatter;
use icu_list::options::ListFormatterOptions;
use icu_locale_core::{Locale, locale};
use laravel::lang;
use laravel::time::civil;

use crate::models::Schema;

/// The language the texts of the application are written in, which the others are translated from.
pub const SOURCE: &str = "en-GB";
const SOURCE_LOCALE: Locale = locale!("en-GB");

const COMPILED_IN: &str = "the data of every language is compiled in";

#[derive(Clone, Debug)]
pub struct Language {
    locale: Locale,
    /// Whether its words are looked up in `lang/`.
    is_translated: bool,
}

impl Language {
    /// The language of whoever the request, or the email, is for.
    pub fn current() -> Self {
        Self {
            // An unknown language is left to the source, as an untranslated text is.
            locale: lang::locale().replace('_', "-").parse().unwrap_or(SOURCE_LOCALE),
            is_translated: true,
        }
    }

    /// The source language, for what has to be the same whoever reads it.
    pub fn source() -> Self {
        Self {
            locale: SOURCE_LOCALE,
            is_translated: false,
        }
    }

    /// Its code, such as `en`.
    pub fn code(&self) -> &str {
        self.locale.id.language.as_str()
    }

    /// The code of the region it is spoken in, such as `GB`, when that is told.
    pub fn region(&self) -> Option<&str> {
        self.locale.id.region.as_ref().map(|region| region.as_str())
    }

    /// The text, which `npm run i18n:extract` finds here as in `lang::get!`.
    pub fn text(&self, text: &str) -> String {
        match self.is_translated {
            true => lang::get!(text),
            false => text.to_owned(),
        }
    }

    /// The form of the text for the number, whose `:count` is the number written out.
    pub fn counted(&self, number: f64, singular: &str, plural: &str) -> String {
        let count = self.number(number);

        match self.is_translated {
            true => lang::choice!(number, singular, plural, count = count),
            false => if number == 1.0 { singular } else { plural }.replace(":count", &count),
        }
    }

    /// A number with its thousands grouped, and its decimals as far as a number keeps them:
    /// `-1,234,567.125`.
    pub fn number(&self, number: f64) -> String {
        // Zero has no sign, even when it is what a negative number is rounded to.
        let rounded = format!("{number:.*}", Schema::MAX_DECIMALS).parse().unwrap_or(number) + 0.0;
        let decimal: Decimal = rounded.to_string().parse().unwrap_or_default();

        DecimalFormatter::try_new((&self.locale).into(), Default::default())
            .expect(COMPILED_IN)
            .format(&decimal)
            .to_string()
    }

    /// `10 May 2024`, or `10 Dec 2024`.
    pub fn date(&self, date: civil::Date) -> String {
        DateTimeFormatter::try_new((&self.locale).into(), YMD::medium())
            .expect(COMPILED_IN)
            .format(&iso(date))
            .to_string()
    }

    /// `10 December 2024`.
    pub fn long_date(&self, date: civil::Date) -> String {
        DateTimeFormatter::try_new((&self.locale).into(), YMD::long())
            .expect(COMPILED_IN)
            .format(&iso(date))
            .to_string()
    }

    /// `10 Dec 2024, 14:30`.
    pub fn date_time(&self, moment: civil::DateTime) -> String {
        let fields = YMDT::medium().with_time_precision(TimePrecision::Minute);
        let moment = DateTime {
            date: iso(moment.date()),
            time: clock(moment.time()),
        };

        DateTimeFormatter::try_new((&self.locale).into(), fields)
            .expect(COMPILED_IN)
            .format(&moment)
            .to_string()
    }

    /// `14:30`.
    pub fn time(&self, time: civil::Time) -> String {
        NoCalendarFormatter::try_new((&self.locale).into(), T::hm())
            .expect(COMPILED_IN)
            .format(&clock(time))
            .to_string()
    }

    /// `one, two and three`.
    pub fn list(&self, items: &[&str]) -> String {
        ListFormatter::try_new_and((&self.locale).into(), ListFormatterOptions::default())
            .expect(COMPILED_IN)
            .format(items.iter())
            .to_string()
    }
}

fn iso(date: civil::Date) -> Date<Iso> {
    Date::try_new_iso(date.year().into(), date.month() as u8, date.day() as u8).expect("a date is one of the calendar")
}

fn clock(time: civil::Time) -> Time {
    Time::try_new(time.hour() as u8, time.minute() as u8, time.second() as u8, 0).expect("a time is one of the clock")
}
