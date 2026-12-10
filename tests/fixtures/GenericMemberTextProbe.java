import java.io.IOException;
import java.lang.reflect.*;
import java.util.*;

public final class GenericMemberTextProbe {
    public interface Definition {
        default <Y> List<? super Y> example(Y... values) { return Collections.emptyList(); }
    }

    public <T extends Number & Comparable<T>, E extends Exception, P> List<? super T[]> compute(
            Map<String, ? extends T> map, E error, P... parts) throws IOException, E {
        return null;
    }

    protected static String[] regular(int id, String... names) { return names; }

    public static class Holder {
        public <T extends CharSequence> Holder(T first, List<? extends T> rest, T... tail) throws IOException {}
    }

    static class GenericBase<Q> {
        public Q convert(Q value) { return value; }
    }

    public static class Specialized extends GenericBase<String> {
        public String convert(String value) { return value; }
    }

    static void compare(Executable executable) {
        System.out.println(executable.toGenericString());
    }

    public static void main(String[] args) throws Exception {
        compare(GenericMemberTextProbe.class.getMethod("compute", Map.class, Exception.class, Object[].class));
        compare(Definition.class.getMethod("example", Object[].class));
        compare(GenericMemberTextProbe.class.getDeclaredMethod("regular", int.class, String[].class));
        compare(Holder.class.getConstructor(CharSequence.class, List.class, CharSequence[].class));
        compare(Specialized.class.getMethod("convert", Object.class));
        compare(Specialized.class.getMethod("convert", String.class));
    }
}
