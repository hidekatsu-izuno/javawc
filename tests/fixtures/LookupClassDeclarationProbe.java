import java.lang.invoke.MethodHandles.Lookup;
import java.lang.reflect.Method;
import java.util.Arrays;

public class LookupClassDeclarationProbe {
    public static void main(String[] args) {
        for (String name : new String[] { "findClass", "accessClass", "ensureInitialized",
                                         "in", "dropLookupMode" }) {
            try {
                Class<?> argument = name.equals("findClass") ? String.class
                        : name.equals("dropLookupMode") ? int.class : Class.class;
                Method method = Lookup.class.getMethod(name, argument);
                System.out.println(method.getName());
                System.out.println(method.getGenericParameterTypes()[0].getTypeName());
                System.out.println(method.getGenericReturnType().getTypeName());
                System.out.println(Arrays.toString(method.getExceptionTypes()));
            } catch (NoSuchMethodException absent) {
                System.out.println("absent " + name);
            }
        }
    }
}
