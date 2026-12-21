package example;

import jakarta.ws.rs.container.ContainerRequestContext;
import jakarta.ws.rs.container.ContainerRequestFilter;
import jakarta.ws.rs.core.Response;
import jakarta.ws.rs.ext.Provider;

@Provider
public class MixedGuard extends Books.StateMapper implements ContainerRequestFilter {
    public void filter(ContainerRequestContext request) {
        request.abortWith(Response.status(403).build());
    }
}
