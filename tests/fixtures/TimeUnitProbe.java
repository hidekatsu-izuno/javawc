import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.time.Duration;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

public class TimeUnitProbe {
    private static final long[] SCALE = {
        1L, 1_000L, 1_000_000L, 1_000_000_000L, 60_000_000_000L,
        3_600_000_000_000L, 86_400_000_000_000L
    };

    private static long direct(TimeUnit from, TimeUnit to, long value) {
        switch (to.ordinal()) {
            case 0: return from.toNanos(value);
            case 1: return from.toMicros(value);
            case 2: return from.toMillis(value);
            case 3: return from.toSeconds(value);
            case 4: return from.toMinutes(value);
            case 5: return from.toHours(value);
            default: return from.toDays(value);
        }
    }

    private static void units() {
        long digest = 1;
        boolean directMatches = true;
        for (TimeUnit from : TimeUnit.values()) {
            for (TimeUnit to : TimeUnit.values()) {
                long big = Math.max(SCALE[from.ordinal()], SCALE[to.ordinal()]);
                long small = Math.min(SCALE[from.ordinal()], SCALE[to.ordinal()]);
                long ratio = big / small;
                long edge = Long.MAX_VALUE / ratio;
                long[] values = {
                    Long.MIN_VALUE, Long.MAX_VALUE, -edge, edge, -edge - 1, edge + 1,
                    -ratio, -ratio + 1, -1, 0, 1, ratio - 1, ratio, ratio + 1
                };
                for (long value : values) {
                    long converted = to.convert(value, from);
                    directMatches &= converted == direct(from, to, value);
                    digest = 31 * digest + converted;
                }
            }
        }
        System.out.println("matrix " + directMatches + " " + digest);
        System.out.println("millis " + TimeUnit.DAYS.toMillis(3) + " "
                + TimeUnit.MICROSECONDS.toMillis(-1999));
        try {
            TimeUnit.SECONDS.convert(1, (TimeUnit) null);
        } catch (NullPointerException e) {
            System.out.println("null source");
        }
    }

    private static void durations() throws Exception {
        System.out.println("duration-zero=" + (Duration.ofSeconds(0) == Duration.ZERO) + ":"
                + (Duration.ofSeconds(1, -1_000_000_000L) == Duration.ZERO) + ":"
                + (Duration.ofMillis(0) == Duration.ZERO) + ":"
                + (Duration.ofNanos(0) == Duration.ZERO));
        Duration adjusted = Duration.ofSeconds(1, -1_234_567_890L);
        System.out.println("adjusted " + adjusted.getSeconds() + " " + adjusted.getNano());
        try {
            Duration.ofSeconds(Long.MIN_VALUE, -1);
        } catch (ArithmeticException e) {
            System.out.println("adjustment overflow " + e.getMessage());
        }
        Method convert;
        try {
            convert = TimeUnit.class.getMethod("convert", Duration.class);
        } catch (NoSuchMethodException e) {
            System.out.println("duration unavailable");
            return;
        }
        Duration[] values = {
            Duration.ofSeconds(Long.MIN_VALUE), Duration.ofSeconds(Long.MAX_VALUE),
            Duration.ofSeconds(Long.MAX_VALUE / 1_000_000_000L + 1),
            Duration.ofSeconds(Long.MIN_VALUE / 1_000_000_000L - 1),
            Duration.ofNanos(Long.MIN_VALUE), Duration.ofNanos(Long.MAX_VALUE),
            Duration.ofSeconds(9_223_372_036L, 854_775_806L),
            Duration.ofSeconds(9_223_372_036L, 854_775_808L),
            Duration.ofSeconds(-9_223_372_037L, 145_224_191L),
            Duration.ofSeconds(-9_223_372_037L, 145_224_193L),
            Duration.ofSeconds(Long.MAX_VALUE, 999_999_999L),
            Duration.ofSeconds(Long.MIN_VALUE, 999_999_999L),
            Duration.ofNanos(-61_000_000_001L), Duration.ofNanos(-59_999_999_999L),
            Duration.ofNanos(-1_999_999), Duration.ofNanos(-1), Duration.ofNanos(0),
            Duration.ofNanos(1), Duration.ofNanos(1_999_999)
        };
        long digest = 1;
        for (TimeUnit unit : TimeUnit.values()) {
            for (Duration duration : values) {
                digest = 31 * digest + (Long) convert.invoke(unit, duration);
            }
        }
        System.out.println("duration " + digest);
        try {
            convert.invoke(TimeUnit.NANOSECONDS, (Object) null);
        } catch (InvocationTargetException e) {
            System.out.println("null duration " + e.getCause().getClass().getSimpleName());
        }
    }

    private static void timedOperations() throws Exception {
        Thread.currentThread().interrupt();
        TimeUnit.DAYS.sleep(-1);
        TimeUnit.DAYS.timedWait(null, 0);
        TimeUnit.DAYS.timedJoin(null, -1);
        System.out.println("nonpositive " + Thread.interrupted());
        try {
            TimeUnit.NANOSECONDS.timedWait(new Object(), 1);
        } catch (IllegalMonitorStateException e) {
            System.out.println("monitor required");
        }
        try {
            TimeUnit.NANOSECONDS.timedWait(null, 1);
        } catch (NullPointerException e) {
            System.out.println("null monitor");
        }
        try {
            TimeUnit.MICROSECONDS.timedJoin(null, 1);
        } catch (NullPointerException e) {
            System.out.println("null thread");
        }
        Object lock = new Object();
        synchronized (lock) {
            Thread.currentThread().interrupt();
            try {
                TimeUnit.MICROSECONDS.timedWait(lock, 1);
            } catch (InterruptedException e) {
                System.out.println("wait interrupt " + Thread.holdsLock(lock)
                        + " " + Thread.currentThread().isInterrupted());
            }
            TimeUnit.NANOSECONDS.timedWait(lock, 1);
            System.out.println("wait timeout " + Thread.holdsLock(lock));
        }
        Thread.currentThread().interrupt();
        try {
            TimeUnit.MILLISECONDS.sleep(1);
        } catch (InterruptedException e) {
            System.out.println("sleep interrupt " + Thread.currentThread().isInterrupted());
        }
        Thread target = new Thread(() -> {});
        TimeUnit.MICROSECONDS.timedJoin(target, 1);
        target.start();
        TimeUnit.SECONDS.timedJoin(target, 5);
        System.out.println("joined " + !target.isAlive());
        System.out.println("timed future " + CompletableFuture.completedFuture("ready")
                .get(Long.MAX_VALUE, TimeUnit.DAYS));
    }

    public static void main(String[] args) throws Exception {
        units();
        durations();
        timedOperations();
    }
}
