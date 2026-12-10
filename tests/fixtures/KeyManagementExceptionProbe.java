import java.security.KeyManagementException;

public final class KeyManagementExceptionProbe {
    private static void locked(String label, KeyManagementException exception) {
        try {
            exception.initCause(new IllegalStateException("replacement"));
            System.out.println(label + "=accepted");
        } catch (IllegalStateException expected) {
            System.out.println(label + "=locked");
        }
    }

    public static void main(String[] args) throws Exception {
        IllegalArgumentException cause = new IllegalArgumentException("cause");
        KeyManagementException explicit = new KeyManagementException("management", cause);
        KeyManagementException derived = new KeyManagementException(cause);
        KeyManagementException nullPair = new KeyManagementException(null, null);
        KeyManagementException nullCause = new KeyManagementException((Throwable) null);
        System.out.println("explicit=" + explicit.getMessage() + "|" + (explicit.getCause() == cause));
        System.out.println("derived=" + derived.getMessage() + "|" + (derived.getCause() == cause));
        System.out.println("nullPair=" + nullPair.getMessage() + "|" + nullPair.getCause());
        System.out.println("nullCause=" + nullCause.getMessage() + "|" + nullCause.getCause());
        locked("explicitCause", explicit);
        locked("derivedCause", derived);
        locked("nullPairCause", nullPair);
        locked("nullDerivedCause", nullCause);
        KeyManagementException empty = new KeyManagementException();
        KeyManagementException named = new KeyManagementException("alone");
        System.out.println("lateCause=" + (empty.initCause(cause) == empty) + "|"
                + (empty.getCause() == cause) + "|" + (named.initCause(cause) == named)
                + "|" + named.getMessage());
        System.out.println("reflection=" + (KeyManagementException.class
                .getConstructor(String.class, Throwable.class).newInstance("reflected", cause).getCause() == cause)
                + "|" + KeyManagementException.class.getConstructor(Throwable.class).newInstance(cause).getMessage());
    }
}
