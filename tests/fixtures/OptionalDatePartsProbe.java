import java.time.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class OptionalDatePartsProbe {
    static void read(DateTimeFormatter fmt, String input) {
        try {
            TemporalAccessor result = fmt.parse(input);
            System.out.println(input + " -> " + result.query(TemporalQueries.localDate())
                + " " + result.query(TemporalQueries.localTime()) + " " + result.query(TemporalQueries.offset())
                + " " + result.query(TemporalQueries.zoneId()));
            for (ChronoField field : new ChronoField[]{ChronoField.YEAR, ChronoField.MONTH_OF_YEAR,
                    ChronoField.DAY_OF_MONTH, ChronoField.HOUR_OF_DAY, ChronoField.MINUTE_OF_HOUR}) {
                if (result.isSupported(field)) System.out.println(field + "=" + result.getLong(field));
            }
        } catch (DateTimeParseException e) {
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) {
        DateTimeFormatter nested = DateTimeFormatter.ofPattern(
            "uuuu[-MM[-dd['T'HH:mm[:ss[.SSS]][XXX]['['VV']']]]]",Locale.US);
        LocalDate date = LocalDate.of(2024,2,29);
        LocalDateTime time = date.atTime(8,9,10,123000000);
        for (TemporalAccessor value : new TemporalAccessor[]{date,time,time.atOffset(ZoneOffset.UTC),
                time.atZone(ZoneId.of("Europe/Paris"))}) {
            String text = nested.format(value);
            System.out.println(text);
            read(nested,text);
        }
        for (String s : new String[]{"2024","2024-02","2024-02-29T08:09","2024-02-29T08:09Z",
                "2024-02-29T08:09:10","2024-02-29T08:09:10.1","2024-02-29T08:",
                "2024-02-29T25:09","2024-02-","2024-2","2024-02-29T08:09+01:00[Bad/Zone]"}) {
            read(nested,s);
        }
        // Failed alternatives must restore input and every field read before the mismatch.
        read(DateTimeFormatter.ofPattern("[MM'!']dd-uuuu"),"17-2024");
        read(DateTimeFormatter.ofPattern("[MM[dd]'!']HHmm"),"1234");
        read(DateTimeFormatter.ofPattern("['T'HH:mm]['T'HH]"),"T07");
        read(DateTimeFormatter.ofPattern("[XXX'!']'Z'"),"Z");
        read(DateTimeFormatter.ofPattern("['['VV']!']'[UTC]'"),"[UTC]");
        read(DateTimeFormatter.ofPattern("[uuuu-]MM-dd"),"02-29");
        System.out.println(DateTimeFormatter.ofPattern("'['uuuu']'[][' bad 'HH]").format(date));
        System.out.println(DateTimeFormatter.ofPattern("uuuu['-'MM['-'dd").format(date));
        try { DateTimeFormatter.ofPattern("uuuu]"); }
        catch (IllegalArgumentException e) { System.out.println(e); }
    }
}
