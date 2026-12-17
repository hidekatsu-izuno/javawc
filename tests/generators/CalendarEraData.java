import java.nio.file.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;

public class CalendarEraData {
    // Provider calendars sharing a Unicode calendar type use the raw
    // Calendar era index. JapaneseChronology itself remaps this index.
    static final class ProviderEra implements TemporalAccessor {
        private final Chronology calendar;
        ProviderEra(String type) {
            calendar = (Chronology) java.lang.reflect.Proxy.newProxyInstance(
                CalendarEraData.class.getClassLoader(), new Class<?>[]{Chronology.class},
                (proxy, method, args) -> {
                    if (method.getName().equals("getCalendarType")) return type;
                    throw new AssertionError(method);
                });
        }
        public boolean isSupported(TemporalField f) { return f == ChronoField.ERA; }
        public long getLong(TemporalField f) {
            if (!isSupported(f)) throw new AssertionError(f);
            return 0;
        }
        @SuppressWarnings("unchecked")
        public <R> R query(TemporalQuery<R> query) {
            if (query == TemporalQueries.chronology()) return (R) calendar;
            return TemporalAccessor.super.query(query);
        }
    }
    public static void main(String[] args) throws Exception {
        List<Era> eras = new ArrayList<>();
        Collections.addAll(eras, JapaneseEra.values());
        Collections.addAll(eras, MinguoEra.values());
        Collections.addAll(eras, ThaiBuddhistEra.values());
        Collections.addAll(eras, HijrahEra.values());
        if (eras.size() != 10) throw new AssertionError(eras);
        for (Era era : eras) {
            System.out.println(era + " " + era.getValue() + " " + era.range(java.time.temporal.ChronoField.ERA));
        }
        ProviderEra[] zero = {new ProviderEra("japanese"), new ProviderEra("islamic")};
        Map<String,StringJoiner> groups = new TreeMap<>();
        for (String line : Files.readAllLines(Paths.get(args[0]))) {
            String tag = line.substring(0, line.indexOf('\t'));
            Locale locale = Locale.forLanguageTag(tag);
            StringJoiner row = new StringJoiner("\t");
            for (Era era : eras) {
                for (TextStyle style : TextStyle.values()) {
                    row.add(era.getDisplayName(style, locale));
                }
            }
            // Some JDKs format dates differently from Era.getDisplayName.
            StringJoiner overrides = new StringJoiner("\t");
            boolean differs = false;
            for (Chronology c : Arrays.asList(JapaneseChronology.INSTANCE, MinguoChronology.INSTANCE, ThaiBuddhistChronology.INSTANCE, HijrahChronology.INSTANCE)) {
                for (Era era : c.eras()) {
                    ChronoLocalDate date = c.dateYearDay(era, era == JapaneseEra.MEIJI ? 6 : era == HijrahEra.AH ? 1445 : 1, 1);
                    for (TextStyle style : TextStyle.values()) {
                        String label = new DateTimeFormatterBuilder().appendText(ChronoField.ERA, style)
                            .toFormatter(locale).format(date);
                        boolean same = label.equals(era.getDisplayName(style, locale));
                        overrides.add(same ? "" : label);
                        differs |= !same;
                    }
                }
            }
            if (differs) row.add(overrides.toString());
            for (Chronology c : Arrays.asList(JapaneseChronology.INSTANCE, MinguoChronology.INSTANCE, ThaiBuddhistChronology.INSTANCE, HijrahChronology.INSTANCE)) {
                String name = c.getDisplayName(TextStyle.FULL, locale);
                for (TextStyle style : TextStyle.values()) {
                    if (!name.equals(c.getDisplayName(style, locale))) throw new AssertionError(tag + " " + c);
                }
                row.add(name);
            }
            for (TextStyle style : TextStyle.values()) {
                DateTimeFormatter formatter = new DateTimeFormatterBuilder()
                    .appendText(ChronoField.MONTH_OF_YEAR, style).toFormatter(locale);
                for (int month = 1; month <= 12; month++) {
                    row.add(formatter.format(HijrahDate.of(1445, month, 1)));
                }
            }
            for (ProviderEra provider : zero) {
                for (TextStyle style : TextStyle.values()) {
                    row.add(new DateTimeFormatterBuilder().appendText(ChronoField.ERA, style)
                        .toFormatter(locale).format(provider));
                }
            }
            groups.computeIfAbsent(row.toString(), k -> new StringJoiner(",")).add(tag);
        }
        List<String> lines = new ArrayList<>();
        groups.forEach((names,tags) -> lines.add(tags + "\t" + names));
        Files.write(Paths.get(args[1]), lines);
    }
}
