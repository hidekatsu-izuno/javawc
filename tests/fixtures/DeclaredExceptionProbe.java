import java.io.FileReader;
import java.io.IOException;
import java.lang.reflect.Executable;
import java.util.Arrays;

public class DeclaredExceptionProbe {
    public static <T> T copy(T source) throws IOException { return source; }

    static void check(Executable method) {
        System.out.println(method.getName());
        System.out.println(Arrays.toString(method.getExceptionTypes()));
        System.out.println(Arrays.toString(method.getGenericExceptionTypes()));
        for (java.lang.reflect.AnnotatedType thrown : method.getAnnotatedExceptionTypes()) {
            System.out.println(thrown.getType().getTypeName());
        }
    }

    public static void main(String[] args) throws Exception {
        check(Thread.class.getMethod("sleep", long.class));
        for (String name : new String[] { "notify", "notifyAll", "wait" }) {
            System.out.println(Object.class.getMethod(name).getModifiers());
        }
        System.out.println(Object.class.getMethod("wait", long.class).getModifiers());
        System.out.println(Object.class.getMethod("wait", long.class, int.class).getModifiers());
        check(Object.class.getMethod("wait", long.class));
        check(FileReader.class.getConstructor(String.class));
        check(DeclaredExceptionProbe.class.getMethod("copy", Object.class));
    }
}
