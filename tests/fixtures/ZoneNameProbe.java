import java.time.*;
import java.time.format.*;
import java.util.*;

public class ZoneNameProbe {
    static void parse(DateTimeFormatter fmt, String text) {
        try {
            ZonedDateTime result = ZonedDateTime.parse(text, fmt);
            System.out.println(text + " -> " + result.getZone().getId() + " " + result.getOffset());
        } catch (DateTimeParseException ex) {
            System.out.println(text + " error " + ex.getErrorIndex());
        }
    }

    public static void main(String[] args) {
        for (String tag : new String[]{"en-US","en-GB","ja-JP","fr-FR","de-DE","zh-CN","es-ES","ar-EG"}) {
            Locale locale = Locale.forLanguageTag(tag);
            for (String pattern : new String[]{"z", "zzzz", "v", "vvvv"}) {
                DateTimeFormatter fmt;
                try { fmt = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm " + pattern, locale); }
                catch (IllegalArgumentException e) { System.out.println(e.getMessage()); continue; }
                System.out.println(tag + " " + pattern);
                for (String id : new String[]{"Asia/Tokyo","America/Los_Angeles","America/New_York",
                        "Europe/Paris","Europe/London","Asia/Kolkata","Australia/Sydney",
                        "Pacific/Auckland","UTC","GMT","UTC+05:30","+03:30"}) {
                    ZoneId zone = ZoneId.of(id);
                    for (int month : new int[]{1,7}) {
                        ZonedDateTime date = LocalDate.of(2024,month,15).atTime(15,30).atZone(zone);
                        parse(fmt, fmt.format(date));
                    }
                }
            }
        }
        for (String pattern : new String[]{"vv", "vvv", "vvvvv"}) {
            try { DateTimeFormatter.ofPattern(pattern); }
            catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        }
        DateTimeFormatter f = DateTimeFormatter.ofPattern("uuuu-MM-dd HH:mm z", Locale.US);
        for (String name : new String[]{"PST","PDT","PT","America/Los_Angeles","xxx"}) {
            parse(f, "2024-11-03 01:30 " + name);
        }
        DateTimeFormatter ci = new DateTimeFormatterBuilder().parseCaseInsensitive()
            .appendPattern("uuuu-MM-dd HH:mm zzzz'!'").toFormatter(Locale.US);
        parse(ci, "2024-06-01 01:00 pacific daylight time!");
        ZonedDateTime now = LocalDate.of(2024, 7, 1).atTime(10, 5).atZone(ZoneId.of("Europe/Paris"));
        System.out.println(f.withLocale(Locale.FRANCE).format(now));
        System.out.println(DateTimeFormatter.ofPattern("VV z zzzz", Locale.US).format(now));
    }
}
