public final class LoaderConstraintInherited extends LoaderCollisionProbe.Receiver
        implements LoaderConstraintInterface {}

interface LoaderConstraintInterface {
    int accept(LoaderCollisionValue value);
}
