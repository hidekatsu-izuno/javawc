public final class LoaderConstraintOverride extends LoaderCollisionProbe.Receiver {
    static { LoaderCollisionProbe.overrideInitialized(); }

    @Override
    public int accept(LoaderCollisionValue value) {
        return 11;
    }
}
