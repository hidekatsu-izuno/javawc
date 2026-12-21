package example;

import jakarta.validation.ConstraintViolationException;
import jakarta.validation.ValidationException;
import jakarta.validation.constraints.*;
import jakarta.ws.rs.*;
import jakarta.ws.rs.core.Response;
import jakarta.ws.rs.ext.*;
import java.util.Collections;

@Path("/validation-fallback")
@Produces("text/plain")
public class ValidationFallback {
    @GET @Size(min=2)
    public String run(@QueryParam("q") @NotNull String q) {
        return switch (q) {
            case "error" -> throw new ValidationException("error");
            case "violation" -> throw new ConstraintViolationException(Collections.emptySet());
            case "other" -> throw new IllegalStateException("other");
            default -> q;
        };
    }

    @Provider
    public static class Broad implements ExceptionMapper<RuntimeException> {
        public Response toResponse(RuntimeException e) {
            return Response.ok("broad", "text/plain").build();
        }
    }
}
