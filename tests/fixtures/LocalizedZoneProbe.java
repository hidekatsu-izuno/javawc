import java.time.Instant;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.util.Locale;

public class LocalizedZoneProbe {
    public static void main(String[] args) {
        DateTimeFormatter plain = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm XXX", Locale.US);
        DateTimeFormatter base = plain.withZone(ZoneId.of("Europe/Paris"));
        for (String tag : new String[]{"en-US", "en-US-u-tz-zzzzz", "ja-JP-u-tz-jptyo",
                "en-US-u-ca-iso8601-tz-usnyc", "en-CA-u-tz-canpg", "en-CA-u-tz-camtr",
                "en-US-u-tz-utc", "en-US-x-u-tz-jptyo"}) {
            Locale locale = Locale.forLanguageTag(tag);
            DateTimeFormatter localized = base.localizedBy(locale);
            System.out.println(tag + " " + plain.localizedBy(locale).getZone() + " "
                    + localized.getZone() + " " + localized.format(Instant.EPOCH));
        }
        for (String key : args) {
            Locale locale = Locale.forLanguageTag("en-US-u-tz-" + key);
            try {
                System.out.println(key + " " + plain.localizedBy(locale).getZone());
            } catch (java.time.DateTimeException ex) {
                System.out.println(key + " " + ex.getClass().getSimpleName());
            }
        }
        System.out.println(base.withLocale(Locale.forLanguageTag("en-US-u-tz-usnyc")).getZone());
    }
}
