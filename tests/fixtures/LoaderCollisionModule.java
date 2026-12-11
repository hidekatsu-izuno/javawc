public final class LoaderCollisionModule {
    public static String counters() {
        return LoaderCollisionValue.next() + ":" + LoaderCollisionProbe.next()
                + ":" + LoaderCollisionValue.next() + ":" + LoaderCollisionProbe.next();
    }

    public static Object[] values() {
        return new Object[] { LoaderCollisionValue.value(), LoaderCollisionProbe.value(),
                new LoaderCollisionValue[] { LoaderCollisionValue.value() }, LoaderCollisionProbe.array() };
    }

    public static String typeChecks(Object plugin, Object app) {
        return (plugin instanceof LoaderCollisionValue) + ":" + (app instanceof LoaderCollisionValue);
    }

    public static Object matrix() {
        return new LoaderCollisionValue[2][1];
    }

    public static String staticMismatch() {
        try {
            return String.valueOf(LoaderCollisionProbe.accept(LoaderCollisionValue.value()));
        } catch (LinkageError failure) {
            return failure.getClass().getName();
        }
    }

    public static String virtualMismatch() {
        try {
            LoaderCollisionProbe.Receiver receiver = (LoaderCollisionProbe.Receiver) LoaderCollisionProbe.receiver();
            return String.valueOf(receiver.accept(LoaderCollisionValue.value()));
        } catch (LinkageError failure) {
            return failure.getClass().getName();
        }
    }

    public static String interfaceMismatch() {
        try {
            LoaderCollisionProbe.ReceiverContract receiver =
                    (LoaderCollisionProbe.ReceiverContract) LoaderCollisionProbe.receiver();
            return String.valueOf(receiver.accept(LoaderCollisionValue.value()));
        } catch (LinkageError failure) {
            return failure.getClass().getName();
        }
    }

    public static String constructorMismatch() {
        try {
            new LoaderCollisionProbe.Receiver(LoaderCollisionValue.value());
            return "constructed";
        } catch (LinkageError failure) {
            return failure.getClass().getName();
        }
    }

    public static String fieldMismatch() {
        try {
            LoaderCollisionProbe.archiveField = LoaderCollisionValue.value();
            return "written";
        } catch (LinkageError failure) {
            return failure.getClass().getName();
        }
    }

    public static int holdConstraint() {
        return LoaderCollisionProbe.accept(null);
    }
}
