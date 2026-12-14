public class BootstrapReleaseProbe {
    public static void main(String[] args) {
        try {
            Class<?> api = Class.forName("java.lang.invoke.ConstantBootstraps");
            System.out.println(api.getName());
            java.lang.reflect.Method invoke = api.getMethod("invoke", java.lang.invoke.MethodHandles.Lookup.class,
                    String.class, Class.class, java.lang.invoke.MethodHandle.class, Object[].class);
            System.out.println(invoke.isVarArgs());
            System.out.println(invoke.getExceptionTypes()[0].getName());
            System.out.println(invoke.getGenericParameterTypes()[2].getTypeName());
            java.lang.reflect.Method cast = api.getMethod("explicitCast", java.lang.invoke.MethodHandles.Lookup.class,
                    String.class, Class.class, Object.class);
            System.out.println(cast.getName());
            System.out.println(cast.getExceptionTypes()[0].getName());
        } catch (ClassNotFoundException e) {
            System.out.println("absent");
        } catch (NoSuchMethodException e) {
            System.out.println("no explicit cast");
        }
    }
}
