package plugins;

public final class OptionalPluginProbe {
    public static final class First {
        static { System.out.println("init first"); }
        public First() { System.out.println("new first"); }
        public First(int marker) { System.out.println("first marker " + marker); }
    }

    public static final class Second {
        static { System.out.println("init second"); }
        public Second() { System.out.println("new second"); }
        public Second(int marker) { System.out.println("second marker " + marker); }
    }

    public static void main(String[] args) throws Exception {
        String[] plugins = {
            "plugins.MissingBefore", First.class.getName(), "plugins.MissingBetween",
            "plugins.OptionalPluginProbe$Second", "plugins.OptionalPluginProbe$First"
        };
        System.out.println("start");
        for (String name : plugins) {
            try {
                Class<?> type = Class.forName(name);
                Object value = type.getDeclaredConstructor().newInstance();
                System.out.println(type.getName() + ":" + (value.getClass() == type) + ":"
                    + (type.getClassLoader() == OptionalPluginProbe.class.getClassLoader()));
                try (java.io.InputStream in = type.getResourceAsStream("marker.txt")) {
                    int marker = in.read();
                    System.out.println("resource " + marker);
                    type.getDeclaredConstructor(int.class).newInstance(marker);
                }
            } catch (ClassNotFoundException missing) {
                System.out.println("missing " + missing.getMessage());
            }
        }
    }
}
