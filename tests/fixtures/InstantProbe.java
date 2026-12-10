import java.time.Duration;
import java.time.Instant;
import java.time.format.DateTimeParseException;
import java.time.temporal.Temporal;
import java.util.Date;

public class InstantProbe {
    private static void value(Instant instant) {
        String millis;
        try {
            millis = Long.toString(instant.toEpochMilli());
        } catch (ArithmeticException e) {
            millis = e.getMessage();
        }
        System.out.println(instant + " " + instant.getEpochSecond() + " " + instant.getNano()
                + " " + millis + " " + instant.hashCode());
    }

    private static void parse(CharSequence text) {
        try {
            value(Instant.parse(text));
        } catch (DateTimeParseException e) {
            System.out.println(e.getParsedString() + " " + e.getErrorIndex() + " " + e.getMessage());
        }
    }

    private static void failure(Runnable operation) {
        try {
            operation.run();
            System.out.println("no exception");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getSimpleName() + " " + e.getMessage()
                    + (e.getCause() == null ? "" : " caused by " + e.getCause()));
        }
    }

    private static void dateBridge() {
        Instant source = Instant.ofEpochSecond(-1, 123456789);
        Date date = Date.from(source);
        System.out.println(date.getTime() + " " + date.toInstant());
        Date subclass = new Date(0) {
            @Override public long getTime() { return -1; }
        };
        System.out.println(subclass.toInstant());
        failure(() -> Date.from(Instant.MAX));
    }

    public static void main(String[] args) {
        System.out.println(Instant.EPOCH == Instant.ofEpochSecond(0));
        System.out.println(Instant.EPOCH == Instant.ofEpochMilli(0));
        value(Instant.MIN);
        value(Instant.MAX);
        value(Instant.ofEpochMilli(Long.MIN_VALUE));
        value(Instant.ofEpochMilli(Long.MAX_VALUE));
        Instant negative = Instant.ofEpochSecond(0, -1);
        value(negative);
        value(negative.plusNanos(2));
        value(negative.plusSeconds(2).minusMillis(1));
        value(negative.minusNanos(Long.MIN_VALUE));
        value(negative.plus(Duration.ofSeconds(2, 1)).minus(Duration.ofMillis(1)));
        Temporal temporal = negative;
        value((Instant) temporal.with(original -> ((Instant) original).plusSeconds(2)));
        System.out.println(negative.isBefore(Instant.EPOCH) + " " + Instant.MAX.isAfter(negative)
                + " " + negative.equals(Instant.ofEpochMilli(-1)));
        System.out.println(Instant.ofEpochSecond(0, 132).compareTo(Instant.ofEpochSecond(0, 9)));
        failure(() -> Instant.MAX.plusNanos(1));
        failure(() -> Instant.MIN.minusNanos(1));
        failure(() -> Instant.ofEpochSecond(Long.MAX_VALUE, 1_000_000_000));
        failure(() -> Instant.EPOCH.minusSeconds(Long.MIN_VALUE));
        failure(() -> Instant.parse(null));

        parse(new StringBuilder("1970-01-01t00:00:00.123400000z"));
        parse("1969-12-31T23:59:59.999999999Z");
        parse("2016-12-31T23:59:60Z");
        parse("2016-12-31T24:00:00Z");
        parse("2000-02-29T00:30:00+01:00");
        parse("2000-02-29T00:30:00-00:00:30");
        parse("-0001-02-28T00:00:00Z");
        parse("+1000000000-12-31T23:59:59.999999999Z");
        parse("2001-02-29T00:00:00Z");
        parse("2000-2-29T00:00:00Z");
        parse("2000-02-29T00:00:00Z-extra");
        parse("2000-02-29T00:00:00+24:00");
        parse("2000-02-29T00:00:00+01:30:99");
        parse("-0000-02-29T00:00:00Z");

        long nowMillis = Instant.now().toEpochMilli();
        System.out.println(Math.abs(nowMillis - System.currentTimeMillis()) < 5000);
        if (args.length > 0 && args[0].equals("date")) {
            dateBridge();
        }
    }
}
