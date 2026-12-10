import java.util.concurrent.atomic.AtomicReference;
import java.util.function.BooleanSupplier;

public class AtomicReferenceModesProbe {
    private static void weak(String mode, BooleanSupplier change, BooleanSupplier stale,
            AtomicReference<String> reference, String expected) {
        boolean changed = false;
        for (int attempt = 0; attempt < 64 && !changed; attempt++) {
            changed = change.getAsBoolean();
        }
        System.out.println(mode + " " + changed + " " + (reference.get() == expected)
                + " " + stale.getAsBoolean());
    }

    public static void main(String[] args) {
        String first = new String("same");
        String second = new String("same");
        AtomicReference<String> reference = new AtomicReference<>();
        reference.setPlain(first);
        System.out.println("reads " + (reference.getPlain() == first) + " "
                + (reference.getOpaque() == first) + " " + (reference.getAcquire() == first));
        reference.setOpaque(second);
        System.out.println("witness " + (reference.compareAndExchange(first, null) == second) + " "
                + (reference.compareAndExchangeAcquire(second, first) == second) + " "
                + (reference.compareAndExchangeRelease(first, null) == first) + " "
                + (reference.getPlain() == null));
        reference.setRelease(first);
        weak("plain", () -> reference.weakCompareAndSetPlain(first, second),
                () -> reference.weakCompareAndSetPlain(first, null), reference, second);
        reference.setRelease(first);
        weak("volatile", () -> reference.weakCompareAndSetVolatile(first, second),
                () -> reference.weakCompareAndSetVolatile(first, null), reference, second);
        reference.setRelease(first);
        weak("acquire", () -> reference.weakCompareAndSetAcquire(first, second),
                () -> reference.weakCompareAndSetAcquire(first, null), reference, second);
        reference.setRelease(first);
        weak("release", () -> reference.weakCompareAndSetRelease(first, second),
                () -> reference.weakCompareAndSetRelease(first, null), reference, second);
    }
}
