import java.text.MessageFormat;
import java.text.ParsePosition;
import java.time.temporal.ChronoField;
import java.time.temporal.TemporalAccessor;
import java.time.*;
import java.util.Locale;

public class MessageTemporalProbe {
    static void show(Locale locale, String style, Object value) {
        try {
            var format = new MessageFormat("[{0," + style + "}]", locale);
            System.out.println(style + " " + format.toPattern() + " " + format.format(new Object[]{value}));
        } catch (IllegalArgumentException ex) {
            System.out.println(style + " " + ex.getMessage());
        }
    }

    static void parse(String style, String text) {
        var format = new MessageFormat("({0," + style + "})", Locale.US);
        var position = new ParsePosition(2);
        var result = format.parse("🌸(" + text + ")tail", position);
        System.out.println(style + " " + position.getIndex() + "/" + position.getErrorIndex());
        if (result != null) {
            var value = (TemporalAccessor) result[0];
            if (value == null) { System.out.println("unresolved"); return; }
            for (var field : new ChronoField[]{ChronoField.EPOCH_DAY, ChronoField.NANO_OF_DAY,
                    ChronoField.INSTANT_SECONDS, ChronoField.OFFSET_SECONDS, ChronoField.NANO_OF_SECOND}) {
                if (value.isSupported(field)) System.out.println(field + "=" + value.getLong(field));
            }
            if (style.equals("ISO_ZONED_DATE_TIME")) System.out.println(ZoneId.from(value));
        }
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        var date = LocalDate.of(2021, 1, 1);
        var time = LocalTime.of(13, 4, 5, 123000000);
        var local = LocalDateTime.of(date, time);
        var zoned = ZonedDateTime.of(local, ZoneId.of("Asia/Tokyo"));
        for (String style : new String[]{"BASIC_ISO_DATE", "ISO_LOCAL_DATE", "ISO_DATE", "ISO_OFFSET_DATE",
                "ISO_LOCAL_TIME", "ISO_OFFSET_TIME", "ISO_TIME", "ISO_LOCAL_DATE_TIME", "ISO_OFFSET_DATE_TIME",
                "ISO_ZONED_DATE_TIME", "ISO_DATE_TIME", "ISO_ORDINAL_DATE", "ISO_WEEK_DATE", "ISO_INSTANT",
                "RFC_1123_DATE_TIME", "dtf_date", "dtf_time", "dtf_datetime,short", "dtf_date,full",
                "dtf_datetime,uuuu/MM/dd HH:mm:ss", "dtf_time,HH:mm"}) {
            show(Locale.US, style, zoned);
            var format = new MessageFormat("{0," + style + "}", Locale.US);
            parse(style, format.format(new Object[]{zoned}));
        }
        parse("iso_week_date", "2021-W53-5");
        parse("iso_ordinal_date", "2023-366");
        parse("iso_date", "2023-02-29");
        parse("iso_date", "2024/02/29");
        parse("dtf_date,uuuu-MM-dd", "2024-13-01");
        show(Locale.US, "basic_iso_date", LocalDate.of(10000, 1, 1));
        show(Locale.US, "basic_iso_date", LocalDate.of(-1, 1, 1));
        parse("iso_instant", "2000-01-01T00:00:00.123456789Z");
        show(Locale.US, "iso_week_date", date);
        show(Locale.US, "iso_ordinal_date", LocalDate.of(2024, 12, 31));
        show(Locale.US, "iso_instant", Instant.EPOCH);
        show(Locale.US, "iso_date_time", local);
        show(Locale.US, "iso_time", time);
        show(Locale.US, "iso_local_date,ignored", date);
        show(Locale.JAPAN, "dtf_date,long", date);
        show(Locale.GERMANY, "dtf_date,MMMM", date);
        show(Locale.US, "iso_date", "wrong");
        show(Locale.US, "iso_offset_date", date);
        show(Locale.US, "iso_unknown", date);
        show(Locale.US, "iso_date", null);
        var mixed = new MessageFormat("{1,iso_date} {0,dtf_time,HH:mm} {2,number,integer} {3,iso_instant}", Locale.US);
        System.out.println(mixed.format(new Object[]{time, date, 1234}));
    }
}
