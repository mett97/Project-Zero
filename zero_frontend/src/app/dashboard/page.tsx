"use client";

import { useState, useEffect } from "react";
import { MessageSquare, Search, Send, File, Settings, AlertCircle, ShoppingBag } from "lucide-react";
import { apiClient } from "@/lib/api";

interface Conversation {
  id: string;
  shop_id: string;
  customer_id?: string;
  assigned_operator_id?: string;
  status: string;
  channel: string;
  subject?: string;
  last_message_preview?: string;
  unread_count_operator: number;
  unread_count_customer: number;
  last_message_at: string;
  closed_at?: string;
  created_at: string;
  updated_at: string;
  customer?: { id: string, name?: string, email?: string }; // if joined, but API does not return it inline currently
}

interface Message {
  id: string;
  shop_id: string;
  conversation_id: string;
  customer_id?: string;
  operator_id?: string;
  sender_type: string;
  message_type: string;
  body_text?: string;
  sent_at: string;
  created_at: string;
}

export default function DashboardPage() {
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [currentMessages, setCurrentMessages] = useState<Message[]>([]);
  const [composerText, setComposerText] = useState("");
  const [loadingChats, setLoadingChats] = useState(true);

  useEffect(() => {
    async function fetchConversations() {
      try {
        const data = await apiClient.get<Conversation[]>("/conversations");
        setConversations(data);
        if (data.length > 0 && !selectedId) {
          setSelectedId(data[0].id);
        }
      } catch (e) {
        console.error("Failed to load conversations", e);
      } finally {
        setLoadingChats(false);
      }
    }
    fetchConversations();
  }, [selectedId]);

  useEffect(() => {
    if (!selectedId) return;
    async function fetchMessages() {
      try {
        const data = await apiClient.get<Message[]>(`/conversations/${selectedId}/messages?limit=50`);
        setCurrentMessages(data);
      } catch (e) {
        console.error("Failed to load messages", e);
      }
    }
    fetchMessages();
  }, [selectedId]);

  const selectedChat = conversations.find((c) => c.id === selectedId);

  const sendMessage = async () => {
    if (!composerText.trim() || !selectedId) return;
    const textToSend = composerText;
    setComposerText("");

    // Optimistic Update: Create a temporary message and show it immediately
    const tempId = `temp-${Date.now()}`;
    const optimisticMessage: Message = {
      id: tempId,
      shop_id: "", // Doesn't matter for UI
      conversation_id: selectedId,
      sender_type: "operator", // We assume we're the operator sending it
      message_type: "text",
      body_text: textToSend,
      sent_at: new Date().toISOString(),
      created_at: new Date().toISOString(),
    };

    setCurrentMessages((prev) => [...prev, optimisticMessage]);

    try {
      await apiClient.post(`/conversations/${selectedId}/messages/text`, {
        body_text: textToSend
      });
      const data = await apiClient.get<Message[]>(`/conversations/${selectedId}/messages?limit=50`);
      setCurrentMessages(data);
    } catch (e) {
      console.error("Failed to send message", e);
      // Revert the optimistic update on failure
      setCurrentMessages((prev) => prev.filter((m) => m.id !== tempId));
      setComposerText(textToSend);
      alert("Errore durante l'invio del messaggio. Riprova.");
    }
  };

  const formatTime = (isoString?: string) => {
    if (!isoString) return "";
    const date = new Date(isoString);
    return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  };

  return (
    <div className="h-[calc(100vh-6rem)] min-h-[600px] flex flex-col md:flex-row gap-4">

      {/* LEFT COLUMN: INBOX */}
      <section className="w-full md:w-80 flex flex-col bg-gray-900 border border-gray-800 rounded-2xl overflow-hidden shadow-sm flex-shrink-0">
        <div className="p-4 border-b border-gray-800 flex justify-between items-center bg-gray-900/50">
          <div>
            <h2 className="text-white font-semibold flex items-center gap-2">
              <MessageSquare className="w-4 h-4 text-indigo-400" />
              Inbox
            </h2>
            <p className="text-xs text-gray-500 mt-1">Live updates active</p>
          </div>
          <span className="bg-indigo-500/10 text-indigo-400 text-xs font-bold px-2 py-1 rounded-full">
            {conversations.length}
          </span>
        </div>

        {/* Toolbar */}
        <div className="p-3 border-b border-gray-800 flex gap-2 bg-gray-950/30">
          <div className="relative flex-1">
            <Search className="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-gray-500" />
            <input
              type="text"
              placeholder="Cerca chat..."
              className="w-full bg-gray-800 border border-gray-700 text-sm text-gray-200 rounded-lg pl-9 pr-3 py-2 outline-none focus:border-indigo-500 focus:ring-1 focus:ring-indigo-500 transition-all"
            />
          </div>
        </div>

        {/* Conversation List */}
        <div className="flex-1 overflow-y-auto p-2 space-y-1">
          {loadingChats ? (
            <p className="text-center text-xs text-gray-500 mt-4">Loading chats...</p>
          ) : conversations.length === 0 ? (
            <p className="text-center text-xs text-gray-500 mt-4">No conversations found.</p>
          ) : conversations.map((conv) => {
            const isUnread = conv.unread_count_operator > 0;
            return (
              <button
                key={conv.id}
                onClick={() => setSelectedId(conv.id)}
                className={`w-full text-left p-3 rounded-xl transition-all duration-200 border ${selectedId === conv.id
                    ? "bg-gradient-to-b from-gray-800 to-gray-800/80 border-indigo-500/50 shadow-md"
                    : "bg-transparent border-transparent hover:bg-gray-800/50"
                  }`}
              >
                <div className="flex justify-between items-start mb-1">
                  <span className={`font-medium ${isUnread ? "text-white" : "text-gray-300"}`}>
                    {conv.subject || "Customer Support"}
                  </span>
                  <span className="text-[10px] text-gray-500 mt-0.5">{formatTime(conv.last_message_at)}</span>
                </div>
                <p className={`text-xs line-clamp-2 ${isUnread ? "text-indigo-200 font-medium" : "text-gray-500"}`}>
                  {conv.last_message_preview || "No messages yet"}
                </p>
                <div className="mt-2 flex gap-1">
                  <span className={`text-[9px] uppercase tracking-wider font-bold px-1.5 py-0.5 rounded-md ${conv.status === 'open' ? 'bg-emerald-500/10 text-emerald-400' : 'bg-gray-700 text-gray-400'
                    }`}>
                    {conv.status}
                  </span>
                </div>
              </button>
            )
          })}
        </div>
      </section>

      {/* MIDDLE COLUMN: TRANSCRIPT & COMPOSER */}
      <section className="flex-1 flex flex-col bg-gray-900 border border-gray-800 rounded-2xl overflow-hidden shadow-sm min-w-0">
        {selectedChat ? (
          <>
            {/* Header */}
            <div className="p-4 border-b border-gray-800 bg-gray-900/50 flex justify-between items-center">
              <div>
                <h2 className="text-white font-semibold">Transcript: {selectedChat.subject || "Customer Support"}</h2>
                <p className="text-xs text-gray-500 mt-1">ID: #{selectedChat.id.split('-')[0]}</p>
              </div>
              <button className="p-1.5 rounded-lg hover:bg-gray-800 text-gray-400 transition-colors">
                <Settings className="w-4 h-4" />
              </button>
            </div>

            {/* Messages Area */}
            <div className="flex-1 overflow-y-auto p-4 space-y-4 bg-gray-950/20">
              {currentMessages.map((msg) => {
                const isOp = msg.sender_type === "operator" || msg.sender_type === "system";
                return (
                  <div key={msg.id} className={`flex ${isOp ? "justify-end" : "justify-start"}`}>
                    <div className={`max-w-[80%] rounded-2xl p-4 ${isOp
                        ? "bg-gradient-to-br from-indigo-600 to-indigo-700 text-white rounded-br-none shadow-md shadow-indigo-500/10"
                        : "bg-gray-800 border border-gray-700 text-gray-200 rounded-bl-none"
                      }`}>
                      <div className="flex justify-between items-baseline mb-1 gap-4">
                        <span className="text-[10px] font-bold uppercase tracking-wider opacity-70">
                          {msg.sender_type === "customer" ? "Cliente" : msg.sender_type === "operator" ? "Operatore" : msg.sender_type}
                        </span>
                        <span className="text-[10px] opacity-50">{formatTime(msg.sent_at)}</span>
                      </div>
                      <p className="text-sm leading-relaxed whitespace-pre-wrap">{msg.body_text}</p>
                    </div>
                  </div>
                );
              })}
            </div>

            {/* Composer */}
            <div className="p-4 bg-gray-900 border-t border-gray-800">
              <div className="relative">
                <textarea
                  value={composerText}
                  onChange={(e) => setComposerText(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' && !e.shiftKey) {
                      e.preventDefault();
                      sendMessage();
                    }
                  }}
                  placeholder="Scrivi una risposta al cliente..."
                  className="w-full bg-gray-950 border border-gray-700 text-sm text-gray-200 rounded-xl p-3 pr-24 min-h-[100px] resize-none outline-none focus:border-indigo-500 focus:ring-1 focus:ring-indigo-500 transition-all placeholder:text-gray-600"
                />
                <div className="absolute bottom-3 right-3 flex gap-2">
                  <button className="p-2 bg-gray-800 hover:bg-gray-700 text-gray-400 hover:text-white rounded-lg transition-colors">
                    <File className="w-4 h-4" />
                  </button>
                  <button
                    onClick={sendMessage}
                    disabled={!composerText.trim()}
                    className="p-2 bg-indigo-600 hover:bg-indigo-500 disabled:opacity-50 disabled:hover:bg-indigo-600 text-white rounded-lg shadow-sm transition-all flex items-center gap-1.5 px-3"
                  >
                    <span className="text-xs font-bold">Invia</span>
                    <Send className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            </div>
          </>
        ) : (
          <div className="flex-1 flex flex-col items-center justify-center text-center p-8">
            <MessageSquare className="w-12 h-12 text-gray-800 mb-4" />
            <h3 className="text-lg font-medium text-gray-400">Nessuna conversazione selezionata</h3>
            <p className="text-sm text-gray-600 mt-2 max-w-sm">
              Seleziona una chat dalla inbox a sinistra per leggere il transcript e rispondere al cliente.
            </p>
          </div>
        )}
      </section>

      {/* RIGHT COLUMN: AUXILIARY PANELS (AI / Catalog) */}
      <section className="hidden xl:flex w-80 flex-col gap-4 flex-shrink-0">
        {/* Mirror Snapshot */}
        <div className="bg-gray-900 border border-gray-800 rounded-2xl p-4 shadow-sm flex-1">
          <h3 className="text-sm font-semibold text-white mb-3 flex items-center gap-2">
            <ShoppingBag className="w-4 h-4 text-emerald-400" />
            Customer Snapshot
          </h3>
          {selectedChat ? (
            <div className="bg-gray-950 rounded-xl p-3 border border-gray-800">
              <div className="text-xs text-gray-500 mb-1">Status</div>
              <div className="text-sm text-gray-300 flex items-center gap-2">
                <div className="w-2 h-2 rounded-full bg-emerald-500"></div>
                Active Session
              </div>
              <div className="mt-3 pt-3 border-t border-gray-800">
                <div className="text-xs text-gray-500 mb-1">Intent tracking</div>
                <div className="flex gap-1 flex-wrap mt-2">
                  <span className="px-2 py-1 bg-gray-800 text-gray-300 text-[10px] rounded-md font-medium border border-gray-700">Product Inquiry</span>
                  <span className="px-2 py-1 bg-gray-800 text-gray-300 text-[10px] rounded-md font-medium border border-gray-700">Size check</span>
                </div>
              </div>
            </div>
          ) : (
            <div className="text-xs text-gray-600 text-center py-8">
              Seleziona una chat
            </div>
          )}
        </div>

        {/* AI Copilot */}
        <div className="bg-gradient-to-b from-indigo-900/20 to-gray-900 border border-indigo-500/20 rounded-2xl p-4 shadow-sm">
          <h3 className="text-sm font-semibold text-indigo-300 mb-3 flex items-center gap-2">
            <AlertCircle className="w-4 h-4" />
            AI Copilot
          </h3>
          <p className="text-xs text-gray-400 leading-relaxed mb-3">
            L'assistente suggerisce risposte in base al catalogo e alle policies dello store. Le integrazioni API arriveranno presto.
          </p>
          <button className="w-full py-2 bg-indigo-500/10 text-indigo-400 hover:bg-indigo-500/20 text-xs font-bold uppercase tracking-wider rounded-lg border border-indigo-500/20 transition-colors">
            Genera suggerimento
          </button>
        </div>
      </section>

    </div>
  );
}
