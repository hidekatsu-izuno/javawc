public class RuntimeLinkageProbe {
    public static void main(String[] names) throws Exception {
        ClassLoader loader = RuntimeLinkageProbe.class.getClassLoader();
        for (String name : names) {
            for (int mode = 0; mode < 3; mode++) {
                System.out.println(name + " " + mode);
                try {
                    switch (mode) {
                        case 0: Class.forName(name); break;
                        case 1: Class.forName(name, false, loader); break;
                        default: loader.loadClass(name);
                    }
                    throw new AssertionError("unexpected load");
                } catch (NoClassDefFoundError error) {
                    if (!(error.getCause() instanceof ClassNotFoundException)) throw error;
                    error.printStackTrace();
                } catch (ClassNotFoundException error) {
                    if (!name.equals("launch.Absent")) throw error;
                    error.printStackTrace();
                }
            }
        }
    }
}
