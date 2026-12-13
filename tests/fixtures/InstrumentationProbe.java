import java.lang.instrument.*;
import java.lang.reflect.*;
import java.util.Arrays;

public class InstrumentationProbe {
    public static void main(String[] args) throws Exception {
        byte[] bytes = {1, 2};
        ClassDefinition def = new ClassDefinition(String.class, bytes);
        Constructor<ClassDefinition> constructor = ClassDefinition.class.getConstructor(Class.class, byte[].class);
        ClassDefinition reflected = constructor.newInstance(Integer.class, bytes);
        System.out.println(reflected.getDefinitionClass() == Integer.class);
        System.out.println(reflected.getDefinitionClassFile() == bytes);
        System.out.println(def.getDefinitionClass() == String.class);
        System.out.println(def.getDefinitionClassFile() == bytes);
        try { new ClassDefinition(null, bytes); }
        catch (NullPointerException e) { System.out.println("missing class"); }
        try { new ClassDefinition(Object.class, null); }
        catch (NullPointerException e) { System.out.println("missing bytes"); }
        Class<Instrumentation> api = Instrumentation.class;
        System.out.println(api.isInterface());
        Method[] methods = Instrumentation.class.getDeclaredMethods();
        String[] names = new String[methods.length];
        for (int i = 0; i < names.length; i++) {
            Method method = methods[i];
            names[i] = method.getName() + " " + method.getParameterCount()
                    + " " + method.isVarArgs() + " " + method.getExceptionTypes().length;
        }
        Arrays.sort(names);
        for (String name : names) System.out.println(name);
    }
}
