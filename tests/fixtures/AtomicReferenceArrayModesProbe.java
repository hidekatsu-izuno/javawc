import java.util.concurrent.atomic.AtomicReferenceArray;
import java.util.function.BooleanSupplier;

public class AtomicReferenceArrayModesProbe {
    private static void weak(String label, BooleanSupplier update, BooleanSupplier stale) {
        boolean changed = false;
        for (int tries = 0; tries < 64 && !changed; tries++) changed = update.getAsBoolean();
        System.out.println(label + "=" + changed + "/" + stale.getAsBoolean());
    }

    public static void main(String[] args) {
        String first = new String("same");
        String second = new String("same");
        AtomicReferenceArray<String> values = new AtomicReferenceArray<>(2);
        values.setPlain(1, first);
        System.out.println("reads=" + (values.getPlain(1) == first) + "/"
                + (values.getOpaque(1) == first) + "/" + (values.getAcquire(1) == first));
        values.setOpaque(1, second);
        System.out.println("witness=" + (values.compareAndExchange(1, first, null) == second) + "/"
                + (values.compareAndExchangeAcquire(1, second, first) == second) + "/"
                + (values.compareAndExchangeRelease(1, first, null) == first) + "/" + (values.get(1) == null));
        values.setRelease(1, first);
        weak("plain", () -> values.weakCompareAndSetPlain(1, first, second),
                () -> values.weakCompareAndSetPlain(1, first, null));
        values.setRelease(1, first);
        weak("volatile", () -> values.weakCompareAndSetVolatile(1, first, second),
                () -> values.weakCompareAndSetVolatile(1, first, null));
        values.setRelease(1, first);
        weak("acquire", () -> values.weakCompareAndSetAcquire(1, first, second),
                () -> values.weakCompareAndSetAcquire(1, first, null));
        values.setRelease(1, first);
        weak("release", () -> values.weakCompareAndSetRelease(1, first, second),
                () -> values.weakCompareAndSetRelease(1, first, null));
        System.out.println("last=" + (values.getAcquire(1) == second) + "/" + (values.get(0) == null));
    }
}
