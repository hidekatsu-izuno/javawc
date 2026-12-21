package example;

import jakarta.validation.ConstraintViolationException;
import jakarta.validation.ValidationException;
import jakarta.validation.constraints.*;
import jakarta.validation.executable.ValidateOnExecution;
import jakarta.ws.rs.*;
import jakarta.ws.rs.core.Response;
import jakarta.ws.rs.ext.*;

@Path("/mapped-errors")
@Produces("text/plain")
public class ValidationMapped implements MappedContract {
    private static int calls;

    @GET
    @Size(min=2, message="result")
    public String run(@QueryParam("q") @NotNull(message="parameter") String q) {
        calls++;
        return q;
    }

    @Path("/mapped-bean")
    public static class Broken {
        @NotNull(message="bean") String missing;
        @GET public String read() { calls++; return "unreachable"; }
    }

    @GET @Path("invalid")
    public String invalid(@QueryParam("n") @NotBlank Integer number) {
        calls++;
        return "unreachable";
    }

    @GET @Path("fail")
    public String fail(@QueryParam("q") @NotNull(message="fail") String q) {
        calls++;
        return "unreachable";
    }

    @GET @Path("count")
    public String count() { return Integer.toString(calls); }

    @Override @GET @Path("override") @ValidateOnExecution
    public String overridden(@QueryParam("q") String q) {
        calls++;
        return "unreachable";
    }

    @Provider
    public static class Violations implements ExceptionMapper<ConstraintViolationException> {
        public Response toResponse(ConstraintViolationException error) {
            var violations = error.getConstraintViolations();
            var v = violations.iterator().next();
            if ("fail".equals(v.getMessage())) throw new ValidationException("mapper");
            return Response.ok(v.getMessage()+"/"+violations.size()+"/"+calls, "text/plain").build();
        }
    }

    @Provider
    public static class Failure implements ExceptionMapper<ValidationException> {
        public Response toResponse(ValidationException error) {
            return Response.ok(error.getClass().getSimpleName()+"/"+calls, "text/plain").build();
        }
    }
}

interface MappedContract {
    String overridden(@NotNull String q);
}
