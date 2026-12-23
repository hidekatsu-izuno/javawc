public class PropertiesProbe {
    private static final String INITIAL = System.getProperty("unjw.probe");

    public static void main(String[] args) {
        System.out.println("initial " + INITIAL);
        System.out.println("args " + System.getProperty("loader.args"));
        System.out.println(args.length);
        for (String arg : args) System.out.println("[" + arg + "]");
    }

    public static class Override {
        public static void main(String[] args) {
            System.out.println("override");
            PropertiesProbe.main(args);
        }
    }
}
