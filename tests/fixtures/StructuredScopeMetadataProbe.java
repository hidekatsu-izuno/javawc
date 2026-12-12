import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.ArrayList;
import java.util.Collections;
import java.util.concurrent.StructuredTaskScope;

public class StructuredScopeMetadataProbe {
    static void inspect(Class<?> type) {
        System.out.println(type.getName() + " " + type.getModifiers());
        ArrayList<String> declarations = new ArrayList<>();
        for (Method m : type.getDeclaredMethods()) {
            if (Modifier.isPublic(m.getModifiers())) declarations.add(m.toGenericString());
        }
        Collections.sort(declarations);
        for (String declaration : declarations) System.out.println(declaration);
    }
    public static void main(String[] args) {
        inspect(StructuredTaskScope.class);
        inspect(StructuredTaskScope.Subtask.class);
        inspect(StructuredTaskScope.Subtask.State.class);
        inspect(StructuredTaskScope.Joiner.class);
        inspect(StructuredTaskScope.Configuration.class);
    }
}
