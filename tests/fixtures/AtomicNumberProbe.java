import java.io.Serializable;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;

@SuppressWarnings("deprecation")
public class AtomicNumberProbe {
    private static final class Derived extends AtomicInteger {
        Derived() {
            super(-7);
        }

        @Override public int intValue() {
            return 0x180fe;
        }

        @Override public String toString() {
            return "derived";
        }
    }

    private static void integer() {
        AtomicInteger value = new AtomicInteger();
        System.out.println("int initial " + value.get() + " " + new AtomicInteger(-7));
        value.set(Integer.MAX_VALUE);
        System.out.println("int arithmetic " + value.getAndIncrement() + " "
                + value.getAndDecrement() + " " + value.incrementAndGet() + " "
                + value.decrementAndGet() + " " + value.addAndGet(3) + " " + value.getAndAdd(-21)
                + " " + value);
        value.lazySet(-129);
        System.out.println("int exchange " + value.getAndSet(12) + " "
                + value.compareAndSet(11, 13) + " " + value.compareAndSet(12, 13)
                + " " + value.weakCompareAndSet(12, 14) + " " + value);
        boolean changed = false;
        for (int attempts = 0; attempts < 64 && !changed; attempts++) {
            changed = value.weakCompareAndSet(13, 14);
        }
        System.out.println("int weak " + changed + " " + value);
        System.out.println("int callbacks " + value.getAndUpdate(n -> n * 2) + " "
                + value.updateAndGet(n -> n - 3) + " " + value.getAndAccumulate(6, (n, x) -> n - x)
                + " " + value.accumulateAndGet(4, (n, x) -> n / x) + " " + value);
        try {
            value.updateAndGet(null);
        } catch (NullPointerException expected) {
            System.out.println("int null " + value);
        }
        try {
            value.getAndAccumulate(0, (n, x) -> { throw new IllegalArgumentException("callback"); });
        } catch (IllegalArgumentException expected) {
            System.out.println("int throw " + expected.getMessage() + " " + value);
        }
        Number number = new Derived();
        System.out.println("int virtual Number " + number.intValue() + " " + number.longValue() + " "
                + number.byteValue() + " " + number.shortValue() + " "
                + (number.floatValue() == -7f) + " " + (number.doubleValue() == -7d) + " " + number);
    }

    private static void longs() {
        AtomicLong value = new AtomicLong();
        System.out.println("long initial " + value.get() + " " + new AtomicLong(-9));
        value.set(Long.MAX_VALUE);
        System.out.println("long arithmetic " + value.getAndIncrement() + " "
                + value.getAndDecrement() + " " + value.incrementAndGet() + " "
                + value.decrementAndGet() + " " + value.addAndGet(3) + " "
                + value.getAndAdd(-21) + " " + value);
        value.lazySet(-4294967297L);
        System.out.println("long exchange " + value.getAndSet(4294967297L) + " "
                + value.compareAndSet(1, 2) + " " + value.compareAndSet(4294967297L, 4294967298L)
                + " " + value.weakCompareAndSet(2, 3) + " " + value);
        boolean changed = false;
        for (int attempts = 0; attempts < 64 && !changed; attempts++) {
            changed = value.weakCompareAndSet(4294967298L, 4294967299L);
        }
        System.out.println("long weak " + changed + " " + value);
        System.out.println("long callbacks " + value.getAndUpdate(n -> n * 2) + " "
                + value.updateAndGet(n -> n - 3) + " "
                + value.getAndAccumulate(6, (n, x) -> n - x)
                + " " + value.accumulateAndGet(4, (n, x) -> n / x) + " " + value);
        try {
            value.accumulateAndGet(0, null);
        } catch (NullPointerException expected) {
            System.out.println("long null " + value);
        }
        try {
            value.getAndUpdate(n -> { throw new IllegalArgumentException("callback"); });
        } catch (IllegalArgumentException expected) {
            System.out.println("long throw " + expected.getMessage() + " " + value);
        }
        Number number = new AtomicLong(4503599627436286L);
        System.out.println("long Number " + number.intValue() + " " + number.longValue() + " "
                + number.byteValue() + " " + number.shortValue() + " "
                + (number.floatValue() == (float) 4503599627436286L) + " "
                + (number.doubleValue() == 4503599627436286d) + " " + number);
    }

    private static void join(Thread thread) {
        try {
            thread.join();
        } catch (InterruptedException exception) {
            throw new IllegalStateException(exception);
        }
    }

    private static void retry() {
        AtomicInteger integer = new AtomicInteger(1);
        AtomicInteger integerCalls = new AtomicInteger();
        Thread replace = new Thread(() -> integer.set(40));
        int witness = integer.getAndUpdate(previous -> {
            integerCalls.incrementAndGet();
            if (previous == 1) {
                replace.start();
                join(replace);
            }
            return previous + 2;
        });
        System.out.println("int retry " + witness + " " + integer + " " + integerCalls);

        AtomicLong longs = new AtomicLong(1);
        AtomicInteger longCalls = new AtomicInteger();
        Thread add = new Thread(() -> longs.addAndGet(4294967300L));
        long next = longs.accumulateAndGet(8, (previous, operand) -> {
            longCalls.incrementAndGet();
            if (previous == 1) {
                add.start();
                join(add);
            }
            return previous + operand;
        });
        System.out.println("long retry " + next + " " + longs + " " + longCalls);

        Thread first = new Thread(() -> {
            for (int i = 0; i < 512; i++) {
                integer.incrementAndGet();
                longs.incrementAndGet();
            }
        });
        Thread second = new Thread(() -> {
            for (int i = 0; i < 512; i++) {
                integer.addAndGet(2);
                longs.addAndGet(2);
            }
        });
        first.start();
        second.start();
        join(first);
        join(second);
        System.out.println("contenders " + integer + " " + longs);
    }

    private static Object number(Class<?> type, long value) {
        if (type == long.class) {
            return Long.valueOf(value);
        }
        return Integer.valueOf((int) value);
    }

    private static void metadata(Number value, Class<?> primitive) throws Exception {
        Class<?> type = value.getClass();
        Field version = type.getDeclaredField("serialVersionUID");
        Field storage = type.getDeclaredField("value");
        int methods = 0;
        int finals = 0;
        for (Method method : type.getDeclaredMethods()) {
            int access = method.getModifiers();
            if ((access & Modifier.PUBLIC) != 0) {
                methods++;
                if ((access & Modifier.FINAL) != 0) {
                    finals++;
                }
            }
        }
        System.out.println(type.getSimpleName() + " API " + methods + " " + finals + " "
                + (type.getSuperclass() == Number.class) + " "
                + (type.getInterfaces().length == 1 && type.getInterfaces()[0] == Serializable.class)
                + " " + type.getDeclaredConstructors().length + " "
                + version.getModifiers() + " " + (version.getType() == long.class)
                + " " + storage.getModifiers() + " " + (storage.getType() == primitive));
        try {
            type.getMethod("getPlain");
        } catch (NoSuchMethodException expected) {
            version.setAccessible(true);
            storage.setAccessible(true);
            storage.set(value, number(primitive, -27));
            System.out.println("modes unavailable " + version.get(null) + " " + storage.get(value)
                    + " " + value);
            return;
        }
        System.out.println("modes available");
    }

    public static void main(String[] args) throws Exception {
        integer();
        longs();
        retry();
        System.out.println("Number constructor " + Number.class.getConstructor().getModifiers());
        metadata(new AtomicInteger(), int.class);
        metadata(new AtomicLong(), long.class);
    }
}
