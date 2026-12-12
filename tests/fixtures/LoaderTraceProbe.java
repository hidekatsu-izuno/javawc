public class LoaderTraceProbe extends ClassLoader {
    LoaderTraceProbe(ClassLoader parent) { super(parent); }

    @Override
    protected Class<?> findClass(String name) throws ClassNotFoundException {
        return super.findClass(name);
    }

    static void lookup(int mode, String name) throws Exception {
        ClassLoader system = ClassLoader.getSystemClassLoader();
        switch (mode) {
            case 0: Class.forName("MissingLiteral"); break;
            case 1: system.loadClass(name); break;
            case 2: new LoaderTraceProbe(system).loadClass(name); break;
            case 3: Class.forName(name, true, new LoaderTraceProbe(null)); break;
            case 4: system.getParent().loadClass(name); break;
            case 5: Class.forName(name, true, null); break;
            case 6: Class.forName(name); break;
            default: Class.forName(name, false, system);
        }
    }

    static class InvalidResult extends ClassLoader {
        @Override
        public Class<?> loadClass(String name) throws ClassNotFoundException {
            if (name.startsWith("throw.")) throw new ClassNotFoundException("custom");
            return name.startsWith("wrong.") ? InvalidResult.class : null;
        }
    }

    static void checkName(String name, ClassLoader loader) throws Exception {
        try {
            System.out.println(Class.forName(name, false, loader));
        } catch (ClassNotFoundException failure) {
            System.out.println(failure);
            System.out.println(failure.getStackTrace()[0]);
        }
    }

    public static void main(String[] args) throws Exception {
        ClassLoader invalid = new InvalidResult();
        for (String name : new String[] {"wrong.Name", "null.Name", "throw.Name",
                "[[Lwrong.Name;", "[Lnull.Name;", "[Lthrow.Name;"}) {
            checkName(name, invalid);
            checkName(name, null);
        }
        for (String name : new String[] {".bad.Name", "bad..Name", "[Lbad.Name", "a.b/c.d"}) {
            checkName(name, ClassLoader.getSystemClassLoader());
        }
        for (int mode = 0; mode < 8; mode++) {
            try {
                lookup(mode, "missing.Test");
            } catch (ClassNotFoundException failure) {
                System.out.println(failure);
                for (StackTraceElement frame : failure.getStackTrace()) {
                    System.out.println(frame);
                }
            }
        }
    }
}
