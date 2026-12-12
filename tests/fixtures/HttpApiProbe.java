import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Type;
import java.lang.reflect.TypeVariable;
import java.net.http.HttpClient;
import java.net.http.HttpHeaders;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.WebSocket;
import java.net.http.WebSocketHandshakeException;
import java.util.Set;
import java.util.TreeSet;

public class HttpApiProbe {
    private static String parameters(TypeVariable<?>[] parameters) {
        String result = "";
        for (TypeVariable<?> variable : parameters) {
            result += " " + variable.getName();
            for (Type bound : variable.getBounds()) result += " extends " + bound.getTypeName();
        }
        return result;
    }

    private static void print(Class<?> type) {
        System.out.println(type.getName() + " " + type.getModifiers());
        Class<?> parent = type.getSuperclass();
        if (parent != null) System.out.println("extends " + parent.getName());
        for (Class<?> iface : type.getInterfaces()) System.out.println("implements " + iface.getName());
        System.out.println("parameters" + parameters(type.getTypeParameters()));
        Type genericParent = type.getGenericSuperclass();
        if (genericParent != null) System.out.println("generic parent " + genericParent.getTypeName());
        for (Type iface : type.getGenericInterfaces()) System.out.println("generic interface " + iface.getTypeName());
        Set<String> signatures = new TreeSet<>();
        for (Field field : type.getDeclaredFields()) {
            if (!Modifier.isPublic(field.getModifiers())) continue;
            signatures.add("field " + field.getModifiers() + " " + field.getName()
                    + " " + field.getType().getName());
        }
        for (Constructor<?> constructor : type.getDeclaredConstructors()) {
            int flags = constructor.getModifiers();
            if (!Modifier.isPublic(flags) && !Modifier.isProtected(flags)) continue;
            String signature = "constructor " + flags;
            for (Class<?> param : constructor.getParameterTypes()) {
                signature += " " + param.getName();
            }
            for (Type param : constructor.getGenericParameterTypes()) {
                signature += " generic " + param.getTypeName();
            }
            signatures.add(signature);
        }
        for (Method method : type.getDeclaredMethods()) {
            if (!Modifier.isPublic(method.getModifiers())) continue;
            String signature = type.getName() + " " + method.getName() + " "
                    + method.getModifiers() + " " + method.getReturnType().getName();
            for (Class<?> param : method.getParameterTypes()) {
                signature += " " + param.getName();
            }
            for (Class<?> exception : method.getExceptionTypes()) {
                signature += " throws " + exception.getName();
            }
            signature += parameters(method.getTypeParameters());
            signature += " generic " + method.getGenericReturnType().getTypeName();
            for (Type param : method.getGenericParameterTypes()) {
                signature += " " + param.getTypeName();
            }
            signatures.add(signature);
        }
        for (String signature : signatures) System.out.println(signature);
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        print(HttpClient.class);
        print(HttpClient.Builder.class);
        print(HttpClient.Redirect.class);
        print(HttpClient.Version.class);
        print(java.net.http.HttpTimeoutException.class);
        print(java.net.http.HttpConnectTimeoutException.class);
        print(WebSocketHandshakeException.class);
        print(HttpRequest.class);
        print(HttpRequest.Builder.class);
        print(HttpResponse.class);
        print(HttpHeaders.class);
        print(HttpRequest.BodyPublisher.class);
        print(HttpRequest.BodyPublishers.class);
        print(HttpResponse.BodyHandler.class);
        print(HttpResponse.BodyHandlers.class);
        print(HttpResponse.BodySubscriber.class);
        print(HttpResponse.BodySubscribers.class);
        print(HttpResponse.ResponseInfo.class);
        print(HttpResponse.PushPromiseHandler.class);
        print(WebSocket.class);
        print(WebSocket.Builder.class);
        print(WebSocket.Listener.class);

        System.out.println(WebSocket.class.getField("NORMAL_CLOSURE").getInt(null));
        WebSocketHandshakeException failure = WebSocketHandshakeException.class
                .getConstructor(HttpResponse.class).newInstance((Object) null);
        Throwable cause = new IllegalArgumentException("handshake");
        System.out.println(failure.getResponse() == null);
        System.out.println(failure.initCause(cause) == failure);
        System.out.println(failure.getCause() == cause);
        Throwable erased = failure;
        try {
            erased.initCause(null);
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println(expected.getCause() == failure);
        }
    }
}
