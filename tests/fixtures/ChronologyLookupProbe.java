import java.time.DateTimeException;
import java.time.chrono.*;
import java.util.Locale;

public class ChronologyLookupProbe {
    public static void main(String[] args) {
        java.util.Set<Chronology> all = Chronology.getAvailableChronologies();
        System.out.println(all.size());
        for (Chronology c : new Chronology[]{IsoChronology.INSTANCE, HijrahChronology.INSTANCE,
                JapaneseChronology.INSTANCE, MinguoChronology.INSTANCE, ThaiBuddhistChronology.INSTANCE}) {
            System.out.println(all.remove(c));
            System.out.println(c.hashCode() == (c.getClass().hashCode() ^ c.getId().hashCode()));
            System.out.println(c + " " + (c == Chronology.of(c.getId()))
                    + " " + (c == Chronology.of(c.getCalendarType())));
        }
        System.out.println(all.isEmpty() + " " + Chronology.getAvailableChronologies().size());
        for (String id : new String[]{"", "iso", "ISO8601", "minguo", "Buddhist", "custom", null}) {
            try {
                System.out.println(Chronology.of(id));
            } catch (DateTimeException | NullPointerException ex) {
                System.out.println(ex);
            }
        }
        for (String tag : new String[]{"en", "th-TH", "zh-TW", "en-u-ca-iso", "en-u-ca-iso8601",
                "ja-JP-u-ca-japanese", "ar-SA-u-ca-islamic", "en-u-ca-islamic-umalqura", "en-u-ca-gregory", "zh-u-ca-roc", "en-u-ca-buddhist", "en-u-ca-unknown", null}) {
            try {
                Locale locale = tag == null ? null : Locale.forLanguageTag(tag);
                System.out.println(tag + " " + Chronology.ofLocale(locale));
            } catch (DateTimeException | NullPointerException ex) {
                System.out.println(ex);
            }
        }
    }
}
