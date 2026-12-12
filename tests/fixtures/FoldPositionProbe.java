import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import static java.lang.invoke.MethodHandles.foldArguments;
import static java.lang.invoke.MethodType.methodType;

public class FoldPositionProbe {
    static String trace = "";
    public static String join(String prefix, int length, String s, long tail) {
        return prefix + length + s + tail;
    }
    public static int length(String s) { return s.length(); }
    public static void log(String s) { trace += s; }
    public static void done() { trace += "!"; }

    public static void main(String[] args) throws Throwable {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        MethodHandle join = lookup.findStatic(FoldPositionProbe.class, "join",
                methodType(String.class, String.class, int.class, String.class, long.class));
        MethodHandle length = lookup.findStatic(FoldPositionProbe.class, "length",
                methodType(int.class, String.class));
        MethodHandle log = lookup.findStatic(FoldPositionProbe.class, "log",
                methodType(void.class, String.class));
        MethodHandle done = lookup.findStatic(FoldPositionProbe.class, "done", methodType(void.class));
        MethodHandle combined = foldArguments(join, 1, length);
        System.out.println((String) combined.invokeExact("p", "abc", 3L));
        MethodHandle logged = foldArguments(foldArguments(combined, 1, log), 3, done);
        System.out.println((String) logged.invokeExact("q", "hello", 4L));
        System.out.println(trace);
        try {
            foldArguments(join, -1, length);
            System.out.println("accepted");
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("negative");
        }
        try {
            foldArguments(join, 2, length);
            System.out.println("accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("rejected");
        }
    }
}
