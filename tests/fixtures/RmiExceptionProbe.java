import java.io.IOException;
import java.rmi.*;
import java.rmi.server.*;

@SuppressWarnings("deprecation")
public final class RmiExceptionProbe {
    private static void locked(Throwable e) {
        try {
            e.initCause(new Exception("late"));
            throw new AssertionError("unlocked cause");
        } catch (IllegalStateException expected) {
            System.out.println("locked/" + (expected.getCause() == e));
        }
    }

    private static final class Custom extends RemoteException {
        Custom(Throwable cause) {
            super("custom", cause);
        }
    }

    public static void main(String[] args) throws Exception {
        Exception cause = new IOException("socket");
        RemoteException plain = new RemoteException();
        System.out.println(plain.getMessage() == null && plain.detail == null);
        locked(plain);
        plain.detail = cause;
        System.out.println(plain.getLocalizedMessage());
        System.out.println(plain.getCause() == cause);
        plain.detail = null;
        System.out.println(plain);
        Throwable error = new AssertionError("error");
        RemoteException[] errors = {
            new Custom(cause), new RemoteException(null, cause),
            new AccessException("access", cause), new ConnectException("connect", cause),
            new ConnectIOException("io", cause), new MarshalException("marshal", cause),
            new ServerException("server", cause), new ServerRuntimeException("runtime", cause),
            new StubNotFoundException("stub", cause), new UnexpectedException("unexpected", cause),
            new UnknownHostException("host", cause), new UnmarshalException("unmarshal", cause),
            new ExportException("export", cause), new SkeletonNotFoundException("skeleton", cause),
            new SocketSecurityException("socket", cause), new ServerError("error", (Error) error),
            new NoSuchObjectException("missing"), new SkeletonMismatchException("mismatch")
        };
        for (RemoteException e : errors) {
            try {
                throw e;
            } catch (IOException caught) {
                System.out.println(caught + "/" + (caught.getCause() == e.detail));
            }
        }
        errors[2].detail = error;
        System.out.println(errors[2].getMessage());
        locked(errors[2]);
        ServerCloneException clone = new ServerCloneException("clone", cause);
        System.out.println(clone + "/" + (clone.detail == clone.getCause()));
        clone.detail = null;
        System.out.println(clone.getMessage() + "/" + clone.getCause());
        locked(clone);
        for (Exception e : new Exception[] { new NotBoundException(), new AlreadyBoundException("bound"),
                new ServerNotActiveException("inactive"), new RMISecurityException("user", "ignored") }) {
            System.out.println(e + "/" + (e.initCause(cause).getCause() == cause));
        }
    }
}
