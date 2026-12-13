package probe;

import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.TransientReference;
import jakarta.inject.Inject;
import jakarta.inject.Provider;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@Dependent
@WebServlet("/*")
public class ServletCdiFailureProbe extends HttpServlet {
    static int live, destroyed, stage;

    @Dependent public static class Resource {
        boolean closed;
        public Resource() { ++live; }
        @PreDestroy void close() {
            closed = true;
            --live;
            if (stage == 4) throw new IllegalStateException("cleanup");
        }
    }

    @Dependent public static class Client {
        final Resource resource;
        @Inject Client(Resource resource) {
            this.resource = resource;
            if (stage == 1) throw new IllegalArgumentException("constructor");
        }
        @PostConstruct void start() {
            if (stage == 2) throw new IllegalArgumentException("start");
        }
        @PreDestroy void stop() { ++destroyed; }
    }

    @Dependent public static class Factory {
        @Inject Resource declaringResource;
        @Produces String create(Resource resource, @TransientReference Resource temporary) {
            if (stage >= 3) throw new IllegalArgumentException("producer");
            return "ok";
        }
    }

    @Inject Provider<Client> clients;
    @Inject Provider<String> products;

    public String result() {
        stage = 0;
        Client first = clients.get();
        String status = products.get();
        for (stage = 1; stage <= 4; stage++) {
            try {
                if (stage >= 3) products.get();
                else clients.get();
                throw new AssertionError("creation succeeded");
            } catch (IllegalArgumentException expected) {
                status += "/" + live + ":" + destroyed + ":" + first.resource.closed;
            }
        }
        return status;
    }

    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.getWriter().println(result());
    }
}
