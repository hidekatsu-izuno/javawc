import jakarta.security.auth.message.*;
import jakarta.security.auth.message.config.*;
import jakarta.security.auth.message.module.*;
import java.util.Map;
import javax.security.auth.Subject;
import javax.security.auth.callback.CallbackHandler;
import javax.security.auth.login.LoginException;

public class JakartaAuthModuleProbe {
    static class Server implements ServerAuthModule, ServerAuthContext {
        private boolean mandatory;

        public void initialize(MessagePolicy request, MessagePolicy response,
                               CallbackHandler handler, Map<String, Object> options) {
            mandatory = request.isMandatory();
        }

        public Class<?>[] getSupportedMessageTypes() {
            return new Class<?>[]{ String.class };
        }

        public AuthStatus validateRequest(MessageInfo info, Subject client, Subject service)
                throws AuthException {
            if (mandatory && client == null)
                throw new AuthException("missing subject", new IllegalArgumentException("client"));
            return AuthStatus.SUCCESS;
        }
    }

    static class Client implements ClientAuthModule {
        public void initialize(MessagePolicy request, MessagePolicy response,
                               CallbackHandler handler, Map<String, Object> options) {}

        public Class<?>[] getSupportedMessageTypes() {
            return new Class<?>[]{ String.class };
        }

        public AuthStatus secureRequest(MessageInfo info, Subject client) {
            return client == null ? AuthStatus.FAILURE : AuthStatus.SEND_CONTINUE;
        }
    }

    public static void main(String[] args) throws Exception {
        Subject client = new Subject();
        ServerAuthModule server = new Server();
        server.initialize(new MessagePolicy(new MessagePolicy.TargetPolicy[0], true), null, null, null);
        System.out.println(server.getSupportedMessageTypes()[0].getName());
        ServerAuthContext context = (ServerAuthContext) server;
        System.out.println(context.validateRequest(null, client, null));
        System.out.println(context.secureResponse(null, null) == AuthStatus.SEND_SUCCESS);
        context.cleanSubject(null, client);
        try {
            context.validateRequest(null, null, null);
        } catch (LoginException ex) {
            System.out.println(ex.getMessage());
            System.out.println(ex.getCause().getMessage());
        }

        ClientAuthModule module = new Client();
        module.initialize(null, null, null, null);
        ClientAuth auth = module;
        System.out.println(auth.secureRequest(null, null));
        System.out.println(auth.secureRequest(null, client));
        System.out.println(auth.validateResponse(null, client, null) == AuthStatus.SUCCESS);
        auth.cleanSubject(null, client);
        System.out.println(AuthStatus.SEND_SUCCESS);
        System.out.println(AuthStatus.SEND_FAILURE);
        System.out.println(AuthStatus.class.getField("SUCCESS").get(null) == AuthStatus.SUCCESS);
        System.out.println(ServerAuth.class.getMethod("secureResponse", MessageInfo.class, Subject.class)
                .getExceptionTypes()[0].getName());

        Throwable cause = new IllegalStateException("cause");
        AuthException wrapped = new AuthException(cause);
        System.out.println(wrapped.getMessage() == null && wrapped.getCause() == cause);
        System.out.println(new AuthException("detail").getMessage());
        System.out.println(new AuthException().initCause(cause).getCause() == cause);
        try {
            new AuthException((Throwable) null).initCause(cause);
        } catch (IllegalStateException expected) {
            System.out.println("locked");
        }
    }
}
