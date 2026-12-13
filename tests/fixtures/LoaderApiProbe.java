import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.TreeSet;

public class LoaderApiProbe {
    public static void main(String[] args) {
        TreeSet<String> signatures = new TreeSet<>();
        for (Method method : ClassLoader.class.getDeclaredMethods()) {
            if ((method.getModifiers() & (Modifier.PROTECTED | Modifier.PUBLIC)) != 0) {
                signatures.add(method.toGenericString());
            }
        }
        for (String signature : signatures) System.out.println(signature);
    }
}
