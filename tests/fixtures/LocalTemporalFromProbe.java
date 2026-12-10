import java.time.DateTimeException;
import java.time.LocalDate;
import java.time.LocalDateTime;
import java.time.LocalTime;
import java.time.OffsetDateTime;
import java.time.ZoneOffset;
import java.time.format.DateTimeFormatter;
import java.time.temporal.ChronoField;
import java.time.temporal.TemporalAccessor;
import java.time.temporal.TemporalField;
import java.time.temporal.TemporalQueries;
import java.time.temporal.TemporalQuery;

public final class LocalTemporalFromProbe {
    private static final class Fields implements TemporalAccessor {
        public boolean isSupported(TemporalField field) {
            return field == ChronoField.EPOCH_DAY || field == ChronoField.NANO_OF_DAY;
        }
        public long getLong(TemporalField field) {
            if (field == ChronoField.EPOCH_DAY) {
                return 2;
            }
            if (field == ChronoField.NANO_OF_DAY) {
                return 61_000_000_002L;
            }
            throw new DateTimeException("unavailable");
        }
    }

    private static final class Queries implements TemporalAccessor {
        private final LocalDate date;
        private final LocalTime time;
        Queries(LocalDate date, LocalTime time) {
            this.date = date;
            this.time = time;
        }

        public boolean isSupported(TemporalField field) {
            return false;
        }
        public long getLong(TemporalField field) {
            throw new DateTimeException("unavailable");
        }
        @SuppressWarnings("unchecked")
        public <T> T query(TemporalQuery<T> query) {
            if (query == TemporalQueries.localDate()) {
                return (T) date;
            }
            if (query == TemporalQueries.localTime()) {
                return (T) time;
            }
            return null;
        }
        public String toString() {
            return "custom date and time";
        }
    }

    public static void main(String[] args) {
        LocalDate date = LocalDate.of(2000, 2, 8);
        LocalTime time = LocalTime.of(10, 11, 12);
        LocalDateTime value = LocalDateTime.of(date, time);
        System.out.println("identity=" + (LocalDate.from(date) == date) + ":"
            + (LocalTime.from(time) == time) + ":" + (LocalDateTime.from(value) == value));
        TemporalAccessor fields = new Fields();
        System.out.println("fields=" + LocalDate.from(fields) + ":" + LocalTime.from(fields)
            + ":" + LocalDateTime.from(fields));
        TemporalAccessor queries = new Queries(date, time);
        System.out.println("queries=" + (LocalDate.from(queries) == date) + ":"
            + (LocalTime.from(queries) == time) + ":" + LocalDateTime.from(queries));
        TemporalAccessor parsed = DateTimeFormatter.ISO_LOCAL_DATE_TIME.parse("2024-02-05T03:04:05.789");
        System.out.println("parsed=" + LocalDate.from(parsed) + ":" + LocalTime.from(parsed)
            + ":" + LocalDateTime.from(parsed));
        OffsetDateTime offset = OffsetDateTime.of(value, ZoneOffset.UTC);
        System.out.println("offset=" + LocalDate.from(offset) + ":" + LocalTime.from(offset)
            + ":" + LocalDateTime.from(offset));
        try {
            LocalDateTime.from(new Queries(date, null));
        } catch (DateTimeException e) {
            System.out.println("missing-time=" + e.getMessage() + ":"
                + e.getCause().getClass().getName() + ":" + e.getCause().getMessage());
        }
        try {
            LocalDate.from(null);
        } catch (NullPointerException e) {
            System.out.println("null=" + e.getMessage());
        }
    }
}
