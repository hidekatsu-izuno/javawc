public class LoaderDelegationProbe {
    static class Parent extends ClassLoader {
        @Override
        public Class<?> loadClass(String name) throws ClassNotFoundException {
            System.out.println("public " + name);
            return super.loadClass(name);
        }
        @Override
        protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
            System.out.println("parent " + name + " " + resolve);
            if (name.equals("returnNull")) return null;
            if (name.equals("deny")) throw new IllegalStateException();
            return super.loadClass(name, resolve);
        }
    }
    static class Child extends ClassLoader {
        Child(ClassLoader parent) { super(parent); }
        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            System.out.println("find " + name + " " + Thread.holdsLock(this));
            return super.findClass(name);
        }
        Class<?> link(String name) throws ClassNotFoundException { return loadClass(name, true); }
    }
    public static void main(String[] args) {
        Child child = new Child(new Parent());
        for (String name : new String[] {"java.lang.String", "absent", "returnNull", "deny"}) {
            try { System.out.println(child.link(name)); }
            catch (Exception e) {
                System.out.println(e);
                for (StackTraceElement f : e.getStackTrace()) System.out.println(f);
            }
        }
    }
}
