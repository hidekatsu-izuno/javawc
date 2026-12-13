import java.time.*;
import java.time.temporal.*;

public class DurationShiftProbe {
    static void show(Duration source, Duration result) {
        System.out.println(result.getSeconds() + "/" + result.getNano() + "/" +
                (result == source) + "/" + (result == Duration.ZERO));
    }

    static Duration shift(Duration d, long n, int op) {
        switch (op) {
            case 0: return d.plusDays(n);
            case 1: return d.minusDays(n);
            case 2: return d.plusHours(n);
            case 3: return d.minusHours(n);
            case 4: return d.plusMinutes(n);
            case 5: return d.minusMinutes(n);
            case 6: return d.plusSeconds(n);
            case 7: return d.minusSeconds(n);
            case 8: return d.plusMillis(n);
            case 9: return d.minusMillis(n);
            case 10: return d.plusNanos(n);
            default: return d.minusNanos(n);
        }
    }

    public static void main(String[] args) {
        for (Duration d : new Duration[]{Duration.ZERO, Duration.ofSeconds(-1, 500000000),
                Duration.ofSeconds(Long.MIN_VALUE, 800000001), Duration.ofSeconds(Long.MAX_VALUE, 1)}) {
            for (long n : new long[]{0, 1, -1, 123456789, -123456789, Long.MIN_VALUE, Long.MAX_VALUE}) {
                for (int op = 0; op < 12; op++) {
                    try { show(d, shift(d, n, op)); }
                    catch (ArithmeticException e) { System.out.println(e); }
                }
                for (ChronoUnit unit : ChronoUnit.values()) {
                    try { show(d, d.plus(n, unit)); }
                    catch (RuntimeException e) { System.out.println(e); }
                    try { show(d, d.minus(n, unit)); }
                    catch (RuntimeException e) { System.out.println(e); }
                }
            }
            show(d, d.withSeconds(0));
            for (int nano : new int[]{-1, 0, 1, 999999999, 1000000000}) {
                try { show(d, d.withNanos(nano)); }
                catch (DateTimeException e) { System.out.println(e); }
            }
            try { show(d, d.plus(0, null)); }
            catch (NullPointerException e) { System.out.println(e); }
            for (int nanos : new int[]{0, 1, 900000000}) {
                try { show(d, d.minus(Duration.ofSeconds(Long.MIN_VALUE, nanos))); }
                catch (ArithmeticException e) { System.out.println(e); }
            }
        }
        try { System.out.println(Duration.of(0, null)); }
        catch (NullPointerException e) { System.out.println(e); }
    }
}
