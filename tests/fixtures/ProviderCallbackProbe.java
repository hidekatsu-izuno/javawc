import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;

public class ProviderCallbackProbe extends ProviderParseProbe {
    int calls;
    int fail;
    DateTimeFormatter nested;
    public String getCalendarType() {
        System.out.print(" type" + ++calls);
        if (nested != null) {
            DateTimeFormatter f = nested;
            nested = null;
            System.out.print(" enter");
            f.parse("Feb PM");
            System.out.print(" leave");
        }
        if (calls == fail) throw new IllegalStateException("type " + calls);
        return calls == 1 ? "roc" : "buddhist";
    }
    int eraValue(int fallback) {
        System.out.print(" era");
        return 1;
    }
    public ChronoLocalDate resolveDate(Map<TemporalField,Long> m, ResolverStyle style) {
        System.out.print(" resolved");
        return null;
    }
    void run(String pattern, String input, int fail) {
        calls = 0;
        this.fail = fail;
        System.out.print(pattern + " " + input + " " + fail);
        DateTimeFormatter f = DateTimeFormatter.ofPattern(pattern, Locale.US).withChronology(this);
        try {
            if (input == null) {
                System.out.print(" -> " + f.format(new Date(LocalDate.of(2024, 4, 1))));
            } else {
                f.parse(input);
            }
        } catch (DateTimeParseException e) {
            System.out.print(" parse " + e.getErrorIndex() + " " + e.getCause());
        } catch (RuntimeException e) {
            System.out.print(" format " + e);
        }
        System.out.println();
    }
    public static void main(String[] args) {
        ProviderCallbackProbe c = new ProviderCallbackProbe();
        String first = System.getProperty("java.specification.version").equals("1.8") ? "R.O.C." : "Minguo";
        String second = first.equals("R.O.C.") ? "B.E." : "BE";
        DateTimeFormatter shared = DateTimeFormatter.ofPattern("MMM a", Locale.US).withChronology(c);
        c.nested = shared;
        shared.parse("Apr AM");
        System.out.println();
        c.nested = shared;
        System.out.println(" -> " + shared.format(c.new Date(LocalDate.of(2024, 4, 1)).atTime(LocalTime.NOON)));
        for (int fail : new int[]{0, 2}) {
            c.run("G G MMM EEE", null, fail);
            c.run("[HH G]G", null, fail);
            c.run("[G HH]G", null, fail);
            c.run("MM", null, fail);
            c.run("G G MMM EEE", first + " " + second + " Apr Mon", fail);
            c.run("['X' G]G", first, fail);
            c.run("[G 'X']G", second, fail);
            c.run("MM G", "bad", fail);
            c.run("G MMM", "bad", fail);
            c.run("MMM a", "Apr AM", fail);
        }
    }
}
