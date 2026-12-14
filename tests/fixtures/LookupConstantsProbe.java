import java.lang.invoke.MethodHandles;
import java.lang.reflect.Field;
import java.lang.reflect.Modifier;

public class LookupConstantsProbe {
    public static void main(String[] args) throws Exception {
        Class<?> lookup = MethodHandles.Lookup.class;
        for (String name : new String[]{"PUBLIC", "PRIVATE", "PROTECTED", "PACKAGE",
                                        "MODULE", "UNCONDITIONAL", "ORIGINAL"}) {
            try {
                Field field = lookup.getField(name);
                System.out.println(name + " " + Modifier.toString(field.getModifiers())
                        + " " + field.getInt(null));
            } catch (NoSuchFieldException expected) {
                System.out.println(name + " absent");
            }
        }
    }
}
