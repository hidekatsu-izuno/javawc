// No symbolic references to the requested types. The same Wasm must work
// with different names supplied by the caller after compilation.
public class OpenClassLookupProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader loader = OpenClassLookupProbe.class.getClassLoader();
        for (String name : args) {
            try {
                Class<?> found = Class.forName(name, false, loader);
                System.out.println(found.getName() + " " + found.isInterface() + " " + found.isArray());
                System.out.println(found == Class.forName(name));
                if (found.isArray()) {
                    System.out.println(found.getComponentType().getName());
                } else {
                    System.out.println(found.getClassLoader() == loader);
                    Class<?> parent = found.getSuperclass();
                    System.out.println(parent == null ? "-" : parent.getName());
                }
            } catch (ClassNotFoundException ex) {
                System.out.println("missing " + name);
            }
        }
    }
}
