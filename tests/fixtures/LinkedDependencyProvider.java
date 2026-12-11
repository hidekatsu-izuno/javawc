public final class LinkedDependencyProvider {
    public static Object touch(boolean enabled) {
        if (!enabled) return null;
        return LinkedDependencyProbe.ArchiveService.increment(3);
    }

    public static Class<?> archiveType() {
        return LinkedDependencyProbe.ArchiveService.class;
    }

    public static int counter() {
        return LinkedDependencyProbe.ArchiveService.counter;
    }

    public static LinkedDependencyProbe.Token create(int number) {
        return LinkedDependencyProbe.ColdService.create(number);
    }

    public static int peer() {
        return LinkedDependencyPeer.next();
    }

    public static String missing() {
        try {
            return LinkedDependencyAbsent.name();
        } catch (NoClassDefFoundError error) {
            return error.getMessage();
        }
    }

    public static String rejected() {
        try {
            return LinkedDependencyRejected.name();
        } catch (UnsupportedClassVersionError error) {
            return error.getMessage();
        }
    }
}

final class LinkedDependencyPeer {
    private static int counter;

    static int next() {
        return ++counter;
    }
}

final class LinkedDependencyAbsent {
    static String name() {
        return "absent";
    }
}

final class LinkedDependencyRejected {
    static String name() {
        return "rejected";
    }
}
