public class StartupPropertiesProbe {
    private static void show() {
        for (String key : new String[]{"loader.home", "loader.config.name", "loader.path",
                "loader.main", "loader.system", "loader.args", "probe.setting", "region"}) {
            System.out.println(key + "=" + System.getProperty(key));
        }
    }

    public static void main(String[] args) {
        for (String arg : args) System.out.println("[" + arg + "]");
        show();
        System.setProperties(null);
        show();
    }
}
