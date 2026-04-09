const API_BASE_URL = process.env.NEXT_PUBLIC_API_BASE_URL || "http://localhost:8080";

export class ApiClient {
  private sessionToken: string | null = null;

  constructor() {
    if (typeof window !== "undefined") {
      this.sessionToken = localStorage.getItem("session_token");
    }
  }

  setToken(token: string) {
    this.sessionToken = token;
    if (typeof window !== "undefined") {
      localStorage.setItem("session_token", token);
    }
  }

  clearToken() {
    this.sessionToken = null;
    if (typeof window !== "undefined") {
      localStorage.removeItem("session_token");
    }
  }

  getToken(): string | null {
    return this.sessionToken;
  }

  async request<T>(path: string, options: RequestInit = {}): Promise<T> {
    const headers: Record<string, string> = {
      "Content-Type": "application/json",
      ...(options.headers as Record<string, string>),
    };

    if (this.sessionToken) {
      headers["Authorization"] = `Bearer ${this.sessionToken}`;
    }

    const response = await fetch(`${API_BASE_URL}${path}`, {
      ...options,
      headers,
    });

    if (response.status === 401) {
      this.clearToken();
      if (typeof window !== "undefined") {
        window.location.href = "/login";
      }
      throw new Error("Unauthorized");
    }

    if (!response.ok) {
      const errorText = await response.text();
      throw new Error(`API error ${response.status}: ${errorText}`);
    }

    return response.json();
  }

  get<T>(path: string): Promise<T> {
    return this.request<T>(path, { method: "GET" });
  }

  post<T>(path: string, body?: unknown): Promise<T> {
    return this.request<T>(path, {
      method: "POST",
      body: body ? JSON.stringify(body) : undefined,
    });
  }

  patch<T>(path: string, body?: unknown): Promise<T> {
    return this.request<T>(path, {
      method: "PATCH",
      body: body ? JSON.stringify(body) : undefined,
    });
  }
}

export const apiClient = new ApiClient();

// Exchange a Shopify App Bridge idToken for a long-lived session token
export async function exchangeSessionToken(
  shop: string,
  host: string,
  idToken: string
): Promise<{
  session_token: string;
  operator: { id: string; email: string; full_name: string | null; role_name: string };
}> {
  const response = await fetch(`${API_BASE_URL}/admin/session/exchange`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ shop, host, id_token: idToken }),
  });

  if (!response.ok) {
    throw new Error(`Session exchange failed: ${response.status}`);
  }

  return response.json();
}
