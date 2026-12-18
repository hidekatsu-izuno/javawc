import java.io.*;
import java.io.ObjectInputFilter.FilterInfo;
import java.io.ObjectInputFilter.Status;
import java.util.function.Predicate;
import static java.io.ObjectInputFilter.*;
import static java.io.ObjectInputFilter.Status.*;

public class ComposedFilterProbe {
    static final class Info implements FilterInfo {
        final Class<?> type;
        Info(Class<?> type) { this.type = type; }
        public Class<?> serialClass() { return type; }
        public long arrayLength() { return 8; }
        public long depth() { return 2; }
        public long references() { return 11; }
        public long streamBytes() { return 95; }
    }

    static class Strings implements Predicate<Class<?>> {
        public boolean test(Class<?> type) { return type.equals(String.class); }
        public String toString() { return "strings"; }
    }

    static int calls;
    static void matrix(Status a, Status b) {
        calls = 0;
        ObjectInputFilter first = i -> a;
        ObjectInputFilter second = i -> { calls++; return b; };
        System.out.println(a + "/" + b + "/" + merge(first, second).checkInput(null) + "/" + calls);
    }

    static void invalid(Runnable test) {
        try { test.run(); throw new AssertionError(); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
    }

    static void roundTrip(ObjectInputFilter filter) throws Exception {
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(buf)) {
            out.writeObject(new String[][] {{"ok"}});
        }
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(buf.toByteArray()))) {
            in.setObjectInputFilter(filter);
            System.out.println(((String[][]) in.readObject())[0][0]);
        } catch (InvalidClassException e) { System.out.println("blocked"); }
    }

    public static void main(String[] args) throws Exception {
        var allow = allowFilter(new Strings(), UNDECIDED);
        var reject = rejectFilter(new Strings(), ALLOWED);
        var combined = merge(allow, reject);
        System.out.println(merge(allow, null) == allow);
        System.out.println(rejectUndecidedClass(combined));
        for (Status a : Status.values()) for (Status b : Status.values()) matrix(a, b);
        ObjectInputFilter trace = info -> {
            System.out.println(info.serialClass() + "/" + info.arrayLength() + "/" + info.depth()
                    + "/" + info.references() + "/" + info.streamBytes());
            return allow.checkInput(info);
        };
        for (Class<?> type : new Class<?>[]{null, String.class, Integer.class,
                String[][].class, Integer[].class, int[][].class, int.class}) {
            Info info = new Info(type);
            System.out.println(allow.checkInput(info) + "/" + reject.checkInput(info)
                    + "/" + combined.checkInput(info) + "/" + rejectUndecidedClass(trace).checkInput(info));
        }
        invalid(() -> allowFilter(null, null));
        invalid(() -> rejectFilter(new Strings(), null));
        invalid(() -> merge(null, allow));
        invalid(() -> rejectUndecidedClass(null));
        invalid(() -> merge(i -> null, allow).checkInput(null));
        invalid(() -> merge(i -> ALLOWED, i -> null).checkInput(null));
        invalid(() -> rejectUndecidedClass(i -> null).checkInput(new Info(String.class)));
        roundTrip(rejectUndecidedClass(allow));
        roundTrip(merge(allow, rejectFilter(Class::isArray, UNDECIDED)));
    }
}
