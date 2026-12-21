package example;

import jakarta.validation.constraints.NotNull;
import jakarta.validation.constraints.Size;
import jakarta.validation.executable.ValidateOnExecution;
import static jakarta.validation.executable.ExecutableType.*;
import jakarta.ws.rs.*;

@ValidateOnExecution(type=ALL)
public abstract class ExecutionBase {
    public abstract String parent(@NotNull String q);

    @ValidateOnExecution(type=NONE)
    public abstract String disabled(@NotNull String q);

    @GET @Path("inherited") @Size(min=4)
    public String inherited() { return "ok"; }
}
