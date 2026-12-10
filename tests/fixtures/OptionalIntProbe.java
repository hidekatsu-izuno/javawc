import java.io.IOException;
import java.lang.reflect.Method;
import java.util.NoSuchElementException;
import java.util.OptionalInt;
import java.util.OptionalLong;
import java.util.function.IntConsumer;
import java.util.function.Supplier;

public class OptionalIntProbe {
    public static void main(String[] args) throws Throwable {
        OptionalInt absent = OptionalInt.empty();
        OptionalInt zero = OptionalInt.of(0);
        OptionalInt minimum = OptionalInt.of(Integer.MIN_VALUE);
        OptionalInt maximum = OptionalInt.of(Integer.MAX_VALUE);
        System.out.println("values=" + absent + "|" + zero + "|" + minimum + "|" + maximum);
        System.out.println("present=" + absent.isPresent() + "|" + zero.isPresent()
                + "|" + minimum.getAsInt() + "|" + maximum.getAsInt());
        System.out.println("equals=" + absent.equals(OptionalInt.empty()) + "|" + absent.equals(zero)
                + "|" + zero.equals(absent) + "|" + minimum.equals(OptionalInt.of(Integer.MIN_VALUE))
                + "|" + maximum.equals(minimum) + "|" + zero.equals(OptionalLong.of(0))
                + "|" + absent.equals(null));
        System.out.println("hashes=" + absent.hashCode() + "|" + zero.hashCode()
                + "|" + minimum.hashCode() + "|" + maximum.hashCode());

        int[] callbacks = {0};
        absent.ifPresent(null);
        maximum.ifPresent(value -> callbacks[0] += value);
        System.out.println("fallbacks=" + minimum.orElse(11) + "|" + absent.orElse(11)
                + "|" + minimum.orElseGet(null) + "|" + absent.orElseGet(() -> --callbacks[0])
                + "|" + maximum.orElseThrow(null) + "|" + callbacks[0]);

        try {
            absent.getAsInt();
        } catch (NoSuchElementException expected) {
            System.out.println("empty=" + expected.getMessage());
        }
        IOException failure = new IOException("provided");
        try {
            absent.orElseThrow(() -> failure);
        } catch (IOException expected) {
            System.out.println("supplied=" + (failure == expected) + "|" + expected.getMessage());
        }
        try {
            absent.orElseThrow(() -> null);
        } catch (NullPointerException expected) {
            System.out.println("null throwable");
        }
        try {
            absent.orElseGet(null);
        } catch (NullPointerException expected) {
            System.out.println("null supplier");
        }
        try {
            maximum.ifPresent(null);
        } catch (NullPointerException expected) {
            System.out.println("null consumer");
        }
        rawSupplier(absent);

        Method throwing = OptionalInt.class.getDeclaredMethod("orElseThrow", Supplier.class);
        System.out.println("checked=" + throwing.getExceptionTypes()[0].getName()
                + "|" + throwing.getTypeParameters()[0].getName()
                + "|" + throwing.getGenericExceptionTypes()[0].getTypeName());
        System.out.println("release=" + hasMethod("ifPresentOrElse", IntConsumer.class, Runnable.class)
                + "|" + hasMethod("orElseThrow") + "|" + hasMethod("isEmpty"));
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private static void rawSupplier(OptionalInt value) throws Throwable {
        try {
            value.orElseThrow((Supplier) () -> "wrong type");
        } catch (ClassCastException expected) {
            System.out.println("raw supplier rejected");
        }
    }

    private static boolean hasMethod(String name, Class<?>... parameters) {
        try {
            OptionalInt.class.getDeclaredMethod(name, parameters);
            return true;
        } catch (NoSuchMethodException omitted) {
            return false;
        }
    }
}
