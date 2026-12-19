import java.lang.reflect.AccessibleObject;
import java.lang.reflect.Constructor;
import java.lang.reflect.Executable;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.ReflectPermission;
import java.security.PermissionCollection;

public class ReflectDeclarationsProbe {
    @Deprecated private int value = 9;
    public void run(@Deprecated String input) {}

    private static void declared(Class<?> owner, String name, Class<?>... arguments) throws Exception {
        Method method = owner.getDeclaredMethod(name, arguments);
        System.out.println(method.getDeclaringClass().getName() + "." + method.getName());
    }

    @SuppressWarnings({"deprecation", "removal"})
    public static void main(String[] args) throws Exception {
        ReflectPermission wildcard = new ReflectPermission("newProxyInPackage.*");
        ReflectPermission specific = new ReflectPermission("newProxyInPackage.example", "ignored");
        System.out.println(wildcard.implies(specific));
        System.out.println(wildcard.implies(new RuntimePermission("newProxyInPackage.example")));
        System.out.println(specific.equals(new ReflectPermission(specific.getName())));
        System.out.println(specific.getActions().isEmpty());
        PermissionCollection permissions = wildcard.newPermissionCollection();
        permissions.add(wildcard);
        System.out.println(permissions.implies(specific));
        System.out.println(permissions.implies(new ReflectPermission("suppressAccessChecks")));

        declared(Method.class, "getParameterAnnotations");
        declared(Constructor.class, "getGenericExceptionTypes");
        declared(Field.class, "getAnnotation", Class.class);
        declared(Executable.class, "getParameterTypes");
        declared(AccessibleObject.class, "trySetAccessible");
        declared(java.lang.reflect.AnnotatedParameterizedType.class, "getAnnotatedOwnerType");
        Field field = ReflectDeclarationsProbe.class.getDeclaredField("value");
        field.setAccessible(true);
        System.out.println(field.getInt(new ReflectDeclarationsProbe()));
        System.out.println(field.getDeclaredAnnotations().length);
        Method run = ReflectDeclarationsProbe.class.getDeclaredMethod("run", String.class);
        System.out.println(run.getParameterAnnotations()[0].length);
        AccessibleObject[] pair = {field, run};
        AccessibleObject.setAccessible(pair, false);
        System.out.println(field.isAccessible() + ":" + run.isAccessible());
        try {
            AccessibleObject.setAccessible(new AccessibleObject[]{field, null}, true);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("after null: " + field.isAccessible());
        }
        AccessibleObject.setAccessible(pair, true);
        System.out.println(field.isAccessible() + ":" + run.isAccessible());
        AccessibleObject.setAccessible(new Field[]{field}, false);
        System.out.println(field.isAccessible() + ":" + run.isAccessible());
    }
}
