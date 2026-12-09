package test.assertions.app;

import javax.tools.ToolProvider;

public final class LayoutApplication {
    private static void statuses(String label, Class<?> systemType) {
        System.out.println(label + " " + systemType.desiredAssertionStatus()
            + " " + LayoutApplication.class.desiredAssertionStatus()
            + " " + Deferred.class.desiredAssertionStatus());
    }

    public static void main(String[] args) {
        ClassLoader launcher = ClassLoader.getSystemClassLoader();
        ClassLoader app = LayoutApplication.class.getClassLoader();
        Class<?> systemType = ToolProvider.getSystemJavaCompiler().getClass();
        System.out.println("loaders " + (launcher != app) + " " + (app.getParent() == launcher)
            + " " + (systemType.getClassLoader() == launcher));
        statuses("initial", systemType);
        launcher.clearAssertionStatus();
        launcher.setDefaultAssertionStatus(true);
        launcher.setClassAssertionStatus("test.assertions.app.Deferred", true);
        statuses("launcher only", systemType);
        app.setDefaultAssertionStatus(false);
        app.setPackageAssertionStatus("test.assertions.app", true);
        app.setClassAssertionStatus("test.assertions.app.LayoutApplication", false);
        statuses("application", systemType);
        System.out.println("late class " + Deferred.exercise());
        app.clearAssertionStatus();
        statuses("cleared application", systemType);
        System.out.println("cached " + Deferred.exercise());
    }
}

final class Deferred {
    static boolean exercise() {
        boolean enabled = false;
        assert enabled = true;
        return enabled;
    }
}
