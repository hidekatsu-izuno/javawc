import java.time.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;

public class FormatterTextMapProbe {
    static void parse(DateTimeFormatter f, String text, ChronoField field) {
        try { System.out.println(f.parse(text).getLong(field)); }
        catch (DateTimeParseException e) { System.out.println(e.getMessage()); }
    }

    static class FailingMap extends AbstractMap<Long,String> {
        public Set<Map.Entry<Long,String>> entrySet() {
            return new AbstractSet<Map.Entry<Long,String>>() {
                public int size() { return 2; }
                public Iterator<Map.Entry<Long,String>> iterator() {
                    return new Iterator<Map.Entry<Long,String>>() {
                        int i;
                        public boolean hasNext() { return i < 2; }
                        public Map.Entry<Long,String> next() {
                            if (i++ == 0) return new SimpleEntry<>(1L,"partial");
                            throw new IllegalStateException("entry failed");
                        }
                    };
                }
            };
        }
    }

    public static void main(String[] args) throws Exception {
        ChronoField field = ChronoField.MONTH_OF_YEAR;
        LocalDate date = LocalDate.of(2024,1,22);
        Map<Long,String> labels = new LinkedHashMap<>();
        labels.put(1L,"A");
        labels.put(2L,"AB");
        labels.put(3L,"A");
        labels.put(4L,"四月");
        labels.put(5L,"🌸");
        DateTimeFormatterBuilder b = new DateTimeFormatterBuilder().parseCaseInsensitive();
        System.out.println(b.appendText(field,labels) == b);
        labels.clear();
        labels.put(1L,"changed");
        DateTimeFormatter fmt = b.toFormatter(Locale.US);
        DateTimeFormatter expanded = b.appendLiteral('-').appendText(field,labels).toFormatter(Locale.JAPAN);
        System.out.println(expanded.format(date));
        for (int m = 1; m <= 6; m++) {
            System.out.println(fmt.format(date.withMonth(m)));
        }
        for (String s : new String[]{"A","a","AB","ab","四月","🌸","6","changed",""}) {
            parse(fmt,s,field);
        }
        DateTimeFormatter combined = new DateTimeFormatterBuilder().appendPattern("uuuu/")
            .append(fmt).appendPattern("/dd").toFormatter(Locale.FRANCE);
        System.out.println(combined.format(date));
        System.out.println(LocalDate.parse("2024/ab/29",combined));
        DateTimeFormatter empty = new DateTimeFormatterBuilder().appendText(field, Collections.emptyMap()).toFormatter();
        System.out.println(empty.format(date));
        parse(empty,"1",field);
        DateTimeFormatter years = new DateTimeFormatterBuilder()
            .appendText(ChronoField.YEAR, Collections.singletonMap(-7L,"minus seven")).toFormatter();
        System.out.println(years.format(date.withYear(-7)));
        System.out.println(years.format(date.withYear(-8)));
        parse(years,"minus seven",ChronoField.YEAR);
        labels.clear();
        labels.put(null, "missing");
        DateTimeFormatter noKey = new DateTimeFormatterBuilder().appendText(field, labels).toFormatter();
        System.out.println(noKey.format(date));
        parse(noKey, "missing", field);
        labels.clear();
        labels.put(1L, null);
        DateTimeFormatter noLabel = new DateTimeFormatterBuilder().appendText(field, labels).toFormatter();
        System.out.println(noLabel.format(date));
        parse(noLabel, "missing", field);
        labels.put(2L, "February");
        DateTimeFormatterBuilder target = new DateTimeFormatterBuilder().appendLiteral("left");
        try { target.appendText(field, labels); }
        catch (NullPointerException e) { System.out.println(e); }
        try { target.appendText(field, new FailingMap()); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        try { target.appendText(field,(Map<Long,String>)null); }
        catch (NullPointerException e) { System.out.println(e); }
        try { target.appendText(null,labels); }
        catch (NullPointerException e) { System.out.println(e); }
        System.out.println(target.appendLiteral("right").toFormatter().format(date));
        System.out.println(DateTimeFormatterBuilder.class.getMethod("appendText",TemporalField.class,Map.class)
            .getGenericParameterTypes()[1].getTypeName());
    }
}
