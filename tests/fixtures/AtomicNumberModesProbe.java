import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.BooleanSupplier;

public class AtomicNumberModesProbe {
    private static void integer() {
        AtomicInteger value = new AtomicInteger();
        value.setPlain(7);
        System.out.println("int reads " + value.getPlain() + " " + value.getOpaque() + " "
                + value.getAcquire());
        value.setOpaque(9);
        System.out.println("int witness " + value.compareAndExchange(7, 9) + " "
                + value.compareAndExchangeAcquire(9, 7) + " "
                + value.compareAndExchangeRelease(7, 9) + " " + value);
        value.setRelease(7);
        weak("int plain", () -> value.weakCompareAndSetPlain(7, 9),
                () -> value.weakCompareAndSetPlain(7, 7), value);
        value.setRelease(7);
        weak("int volatile", () -> value.weakCompareAndSetVolatile(7, 9),
                () -> value.weakCompareAndSetVolatile(7, 7), value);
        value.setRelease(7);
        weak("int acquire", () -> value.weakCompareAndSetAcquire(7, 9),
                () -> value.weakCompareAndSetAcquire(7, 7), value);
        value.setRelease(7);
        weak("int release", () -> value.weakCompareAndSetRelease(7, 9),
                () -> value.weakCompareAndSetRelease(7, 7), value);
    }

    private static void longs() {
        AtomicLong value = new AtomicLong();
        long off = (1L << 32) + 7;
        long on = (2L << 32) + 7;
        value.setPlain(off);
        System.out.println("long reads " + value.getPlain() + " " + value.getOpaque() + " "
                + value.getAcquire());
        value.setOpaque(on);
        System.out.println("long witness " + value.compareAndExchange(off, on) + " "
                + value.compareAndExchangeAcquire(on, off) + " "
                + value.compareAndExchangeRelease(off, on) + " " + value);
        value.setRelease(off);
        weak("long plain", () -> value.weakCompareAndSetPlain(off, on),
                () -> value.weakCompareAndSetPlain(off, off), value);
        value.setRelease(off);
        weak("long volatile", () -> value.weakCompareAndSetVolatile(off, on),
                () -> value.weakCompareAndSetVolatile(off, off), value);
        value.setRelease(off);
        weak("long acquire", () -> value.weakCompareAndSetAcquire(off, on),
                () -> value.weakCompareAndSetAcquire(off, off), value);
        value.setRelease(off);
        weak("long release", () -> value.weakCompareAndSetRelease(off, on),
                () -> value.weakCompareAndSetRelease(off, off), value);
    }

    private static void weak(String mode, BooleanSupplier set, BooleanSupplier stale, Number value) {
        boolean changed = false;
        for (int attempts = 0; attempts < 64 && !changed; attempts++) {
            changed = set.getAsBoolean();
        }
        System.out.println(mode + " " + changed + " " + value + " " + stale.getAsBoolean());
    }

    public static void main(String[] args) {
        integer();
        longs();
    }
}
