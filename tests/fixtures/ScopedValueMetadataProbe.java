public class ScopedValueMetadataProbe {
    static void inspect(String name) throws Exception {
        try {
            Class<?> type = Class.forName(name);
            System.out.println(type.getName() + " " + type.getModifiers());
            String[] methods = new String[32];
            int n = 0;
            for (java.lang.reflect.Method method : type.getDeclaredMethods()) {
                if (java.lang.reflect.Modifier.isPublic(method.getModifiers()))
                    methods[n++] = method.toGenericString();
            }
            java.util.Arrays.sort(methods, 0, n);
            for (int i = 0; i < n; i++) System.out.println(methods[i]);
        } catch (ClassNotFoundException missing) {
            System.out.println("missing " + name);
        }
    }
    public static void main(String[] args) throws Exception {
        inspect("java.lang.ScopedValue");
        inspect("java.lang.ScopedValue$Carrier");
        inspect("java.lang.ScopedValue$CallableOp");
    }
}
