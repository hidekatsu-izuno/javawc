public class LoaderLibraryProbe extends ClassLoader {
    @Override
    protected String findLibrary(String name) {
        return "custom".equals(name) ? "/example" : super.findLibrary(name);
    }

    public static void main(String[] args) throws Exception {
        LoaderLibraryProbe loader = new LoaderLibraryProbe();
        for (String name : new String[]{"custom", "other", null}) {
            System.out.println(loader.findLibrary(name));
        }
        System.out.println(ClassLoader.class.getDeclaredMethod("findLibrary", String.class).getModifiers());
        try {
            ClassLoader.class.getDeclaredMethod("findClass", String.class, String.class);
            System.out.println("module overload");
        } catch (NoSuchMethodException absent) {
            System.out.println("legacy");
        }
    }
}
