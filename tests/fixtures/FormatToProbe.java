import java.io.IOException;
import java.time.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class FormatToProbe implements Appendable {
    int calls;
    Exception failure;
    public Appendable append(CharSequence value) throws IOException {
        System.out.println(++calls + "/" + value.getClass().getName() + "/" + value);
        if (failure instanceof IOException) throw (IOException) failure;
        if (failure != null) throw (RuntimeException) failure;
        return this;
    }
    public Appendable append(char c) { throw new AssertionError(); }
    public Appendable append(CharSequence cs, int start, int end) { throw new AssertionError(); }

    private static class ObservedField implements TemporalField {
        final StringBuilder output;
        ObservedField(StringBuilder output) { this.output = output; }
        public TemporalUnit getBaseUnit() { return ChronoUnit.DAYS; }
        public TemporalUnit getRangeUnit() { return ChronoUnit.MONTHS; }
        public ValueRange range() { return ValueRange.of(1, 31); }
        public ValueRange rangeRefinedBy(TemporalAccessor t) { return range(); }
        public boolean isDateBased() { return true; }
        public boolean isTimeBased() { return false; }
        public boolean isSupportedBy(TemporalAccessor t) { return true; }
        public long getFrom(TemporalAccessor t) {
            System.out.println("before field=" + output);
            return t.getLong(ChronoField.DAY_OF_MONTH);
        }
        public <R extends Temporal> R adjustInto(R t, long value) { throw new UnsupportedOperationException(); }
    }

    private static void partial(DateTimeFormatter formatter, TemporalAccessor value) {
        StringBuilder target = new StringBuilder("prefix:");
        try {
            formatter.formatTo(value, target);
            System.out.println(target);
        } catch (DateTimeException error) {
            System.out.println(target + "/" + error.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        FormatToProbe sink = new FormatToProbe();
        LocalDate date = LocalDate.of(2024, 2, 29);
        DateTimeFormatter f = DateTimeFormatter.ofPattern("uuuu-MM-dd", Locale.ROOT);
        StringBuilder sb = new StringBuilder("date=");
        f.formatTo(date, sb);
        System.out.println(sb);
        partial(f, Year.of(2024));
        partial(DateTimeFormatter.ISO_LOCAL_DATE_TIME, date);
        partial(DateTimeFormatter.ofPattern("uuuu['/'MM]'-'HH"), Year.of(2024));
        partial(DateTimeFormatter.ofPattern("uuuu['/'MM]'-'HH"), date);
        partial(DateTimeFormatter.ofPattern("uuuu['/'MM['/'dd]]"), YearMonth.of(2024, 2));
        partial(DateTimeFormatter.ISO_ZONED_DATE_TIME, date.atStartOfDay(ZoneId.of("Asia/Tokyo")));
        StringBuilder observed = new StringBuilder("start=");
        ObservedField field = new ObservedField(observed);
        new DateTimeFormatterBuilder().appendPattern("uuuu-").appendValue(field)
                .appendLiteral('/').appendValue(field).appendLiteral('!')
                .toFormatter(Locale.ROOT).formatTo(date, observed);
        System.out.println(observed);
        observed.setLength(0);
        DateTimeFormatter optional = new DateTimeFormatterBuilder()
                .appendLiteral("start").optionalStart().appendLiteral("🌏").appendValue(field)
                .appendPattern(" HH").optionalEnd().appendLiteral('/').appendValue(field)
                .toFormatter(Locale.ROOT);
        optional.formatTo(date, observed);
        System.out.println(observed);
        observed.setLength(0);
        optional.formatTo(date.atTime(8, 30), observed);
        System.out.println(observed);
        f.formatTo(date, sink);
        try { f.formatTo(Year.of(2024), sink); }
        catch (DateTimeException e) { System.out.println(e.getClass().getName() + "/" + sink.calls); }
        try { f.formatTo(null, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { f.formatTo(date, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        sink.failure = new IOException("full");
        try { f.formatTo(date, sink); }
        catch (DateTimeException e) { System.out.println(e.getMessage() + "/" + (e.getCause() == sink.failure)); }
        sink.failure = new IllegalArgumentException();
        try { f.formatTo(date, sink); }
        catch (IllegalArgumentException e) { System.out.println(e == sink.failure); }
    }
}
