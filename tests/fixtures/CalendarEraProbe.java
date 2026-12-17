import java.time.*;
import java.time.chrono.*;
import java.time.format.TextStyle;
import java.time.temporal.*;
import java.util.*;

public class CalendarEraProbe {
    static void check(Era era) {
        System.out.println(era + " " + era.getValue() + " " + era.range(ChronoField.ERA)
                + " " + era.get(ChronoField.ERA) + " " + era.getLong(ChronoField.ERA)
                + " " + era.isSupported(ChronoField.YEAR) + " " + era.query(TemporalQueries.precision()));
        for (String tag : new String[]{"en-US","ja-JP","zh-TW","th-TH","ar-SA","fr-FR","ko-KR","de-DE"}) {
            Locale locale = Locale.forLanguageTag(tag);
            for (TextStyle style : TextStyle.values()) {
                System.out.println(tag + " " + style + " " + era.getDisplayName(style, locale));
            }
        }
        try { era.range(ChronoField.YEAR); }
        catch (DateTimeException ex) { System.out.println(ex.getClass().getName()); }
    }
    public static void main(String[] args) {
        if (args.length != 0) {
            Era[][] calendars = {JapaneseEra.values(), MinguoEra.values(),
                    ThaiBuddhistEra.values(), HijrahEra.values()};
            for (String tag : args) {
                Locale locale = Locale.forLanguageTag(tag);
                StringBuilder row = new StringBuilder(tag);
                for (Era[] calendar : calendars) {
                    for (Era era : calendar) {
                        for (TextStyle style : TextStyle.values()) {
                            row.append('\t').append(era.getDisplayName(style, locale));
                        }
                    }
                }
                for (Chronology c : new Chronology[]{JapaneseChronology.INSTANCE, MinguoChronology.INSTANCE, ThaiBuddhistChronology.INSTANCE, HijrahChronology.INSTANCE}) {
                    for (TextStyle style : TextStyle.values()) {
                        row.append('\t').append(c.getDisplayName(style, locale));
                    }
                }
                System.out.println(row);
            }
            return;
        }
        for (JapaneseEra e : JapaneseEra.values()) {
            check(e);
            System.out.println(e == JapaneseEra.of(e.getValue()) && e == JapaneseEra.valueOf(e.toString()));
        }
        for (MinguoEra e : MinguoEra.values()) {
            check(e);
            System.out.println(e == MinguoEra.of(e.getValue()) && e == MinguoEra.valueOf(e.name()));
        }
        for (ThaiBuddhistEra e : ThaiBuddhistEra.values()) {
            check(e);
            System.out.println(e == ThaiBuddhistEra.of(e.getValue()) && e == ThaiBuddhistEra.valueOf(e.name()));
        }
        for (HijrahEra e : HijrahEra.values()) {
            check(e);
            System.out.println(e == HijrahEra.of(e.getValue()) && e == HijrahEra.valueOf(e.name()));
        }
        JapaneseEra[] copy = JapaneseEra.values();
        copy[0] = JapaneseEra.HEISEI;
        System.out.println(JapaneseEra.values()[0] == JapaneseEra.MEIJI);
        System.out.println(JapaneseEra.class.isEnum() + " " + MinguoEra.class.isEnum());
        for (int v : new int[]{-2, -1, 0, 1, 2, 3, 4}) {
            try { System.out.println(JapaneseEra.of(v)); } catch(DateTimeException e) { System.out.println(e.getMessage()); }
            try { System.out.println(HijrahEra.of(v)); } catch(DateTimeException e) { System.out.println(e.getMessage()); }
            try { System.out.println(MinguoEra.of(v)); } catch(DateTimeException e) { System.out.println(e.getMessage()); }
            try { System.out.println(ThaiBuddhistEra.of(v)); } catch(DateTimeException e) { System.out.println(e.getMessage()); }
        }
        try { JapaneseEra.valueOf("REIWA"); } catch(IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { JapaneseEra.valueOf(null); } catch(NullPointerException e) { System.out.println(e.getMessage()); }
    }
}
